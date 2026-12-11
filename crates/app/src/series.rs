//! Keeping series and their best photos up to date
//! (`docs/features/series.rst`).
//!
//! Series are recomputed from scratch (capture times, perceptual hashes,
//! CLIP embeddings, technical and aesthetic scores, faces, decisions, the
//! user's edits and choices, settings), together with every photo's
//! combined quality score, whenever an input changes: right away after an
//! edit, a choice or a settings change, and debounced while analysis,
//! imports and culling change data. With 10,000 photos a run takes
//! milliseconds; when picks or rejects changed, the personal taste model
//! is retrained first (`taste`), which takes up to about a second.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use picturesque_core::clip::Embedding;
use picturesque_core::photo::PhotoId;
use picturesque_core::quality::TechnicalScores;
use picturesque_core::ranking::{
    Candidate, Contender, FaceSignal, Standing, best, is_keeper, photo_quality, rank,
};
use picturesque_core::series::{
    EditLevel, Edits, SUBJECT_PROMPTS, SeriesEdit, SeriesFacts, SeriesInput, Subject, SubjectCues,
    build_tree, classify_subject, zero_shot_cues,
};
use picturesque_core::taste::blend;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::analysis::clip::{ClipAnalyzer, aesthetic_score};
use crate::analysis::faces::{
    FaceAnalyzer, FaceView, faces as faces_of, signal as face_signal, signatures as signatures_of,
};
use crate::analysis::pose::{MainPerson, PoseAnalyzer, main_of};
use crate::analysis::similarity::SimilarityAnalyzer;
use crate::analysis::technical::TechnicalAnalyzer;
use crate::ports::catalog::{CatalogError, PhotoCatalog, PhotoScore, SeriesPhoto, StoredSeries};
use crate::ports::events::{AppEvent, EventSink};
use crate::ports::settings::SettingsStore;
use crate::search::TextSearch;
use crate::taste::{Shared, TasteService};

/// Quiet time before a requested recompute runs.
pub const DEBOUNCE: Duration = Duration::from_secs(1);
/// Longest a requested recompute waits while requests keep coming (during
/// analysis), so series appear as photos are analyzed.
pub const MAX_WAIT: Duration = Duration::from_secs(5);

/// Sent when series membership changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SeriesStatus {
    /// Number of series (time groups).
    pub series: usize,
    /// Photos in a series.
    pub photos: usize,
    /// Number of leaves: subject, pose, view and camera-settings splits of
    /// the series, each with its own best photo.
    pub leaves: usize,
}

/// Which boundary a correction moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SeriesLevelView {
    /// The boundary of a series (time group).
    #[default]
    Group,
    /// The boundary of a pose within a series.
    Pose,
}

impl From<SeriesLevelView> for EditLevel {
    fn from(l: SeriesLevelView) -> Self {
        match l {
            SeriesLevelView::Group => Self::Group,
            SeriesLevelView::Pose => Self::Pose,
        }
    }
}

/// What a series' photos mainly show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SubjectView {
    Person,
    Animal,
    Other,
}

impl From<Subject> for SubjectView {
    fn from(s: Subject) -> Self {
        match s {
            Subject::Person => Self::Person,
            Subject::Animal => Self::Animal,
            Subject::Other => Self::Other,
        }
    }
}

/// A user's correction of the series boundary before a photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SeriesEditView {
    /// The photo starts a new series.
    Split,
    /// The photo joins the series of the photo before it.
    Join,
}

impl From<SeriesEditView> for SeriesEdit {
    fn from(e: SeriesEditView) -> Self {
        match e {
            SeriesEditView::Split => Self::Split,
            SeriesEditView::Join => Self::Join,
        }
    }
}

impl From<SeriesEdit> for SeriesEditView {
    fn from(e: SeriesEdit) -> Self {
        match e {
            SeriesEdit::Split => Self::Split,
            SeriesEdit::Join => Self::Join,
        }
    }
}

/// A photo's series, returned by `photo_series`, `edit_series` and
/// `choose_best`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SeriesView {
    #[ts(type = "number")]
    pub photo_id: i64,
    /// The series' id (its first photo); `null` when the photo is in no
    /// series.
    #[ts(type = "number | null")]
    pub series_id: Option<i64>,
    /// All photos of the series in hierarchy order: pose, view angle,
    /// camera settings, capture time (empty when in no series).
    #[ts(type = "number[]")]
    pub photo_ids: Vec<i64>,
    /// The user's correction of the series boundary before this photo.
    pub edit: Option<SeriesEditView>,
    /// The user's correction of the pose boundary before this photo.
    pub pose_edit: Option<SeriesEditView>,
    /// The photo's leaf (same subject, pose, view and camera settings):
    /// its first photo's id.
    #[ts(type = "number | null")]
    pub leaf_id: Option<i64>,
    /// The leaf's photos in capture order.
    #[ts(type = "number[]")]
    pub leaf_photo_ids: Vec<i64>,
    pub subject: Option<SubjectView>,
    /// 1-based pose number; `null` for subjects without poses.
    pub pose: Option<u32>,
    /// 1-based view angle number within the pose.
    pub view: Option<u32>,
    /// Camera settings of the leaf, for example `45mm f/4 1/250`.
    pub settings_tag: Option<String>,
    /// The best photo of the leaf.
    #[ts(type = "number | null")]
    pub best_photo_id: Option<i64>,
    /// Whether the user chose the best photo (rather than the ranking).
    pub best_chosen: bool,
    /// The leaf's photos best first, with their scores (0–1, `null` until
    /// analyzed).
    pub ranking: Vec<RankedView>,
}

/// A photo's place in its series' ranking.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RankedView {
    #[ts(type = "number")]
    pub photo_id: i64,
    pub score: Option<f32>,
}

/// Arguments of `choose_best`.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ChooseBestArgs {
    #[ts(type = "number")]
    pub photo_id: i64,
    /// `false` withdraws the choice, returning to the ranking.
    pub best: bool,
}

/// Arguments of `edit_series`.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct EditSeriesArgs {
    #[ts(type = "number")]
    pub photo_id: i64,
    /// `null` removes the correction.
    pub edit: Option<SeriesEditView>,
    /// Which boundary to move; the series (default) or the pose.
    #[serde(default)]
    pub level: SeriesLevelView,
}

/// Pixels of the analysis image (longest edge) the faces were found in.
const ANALYSIS_EDGE: f32 = 1024.0;

/// Size in pixels of the largest face, as measured in the analysis image.
fn face_px(faces: &[FaceView]) -> Option<u32> {
    faces
        .iter()
        .map(|f| (f.width.max(f.height) * ANALYSIS_EDGE) as u32)
        .max()
}

/// Head yaw of the largest face with one, in degrees.
fn head_yaw_of(faces: &[FaceView]) -> Option<f32> {
    faces
        .iter()
        .filter(|f| f.yaw.is_some())
        .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
        .and_then(|f| f.yaw)
}

/// The face signature of the photo's main person: of the largest face that
/// holds one of the person's head keypoints (nose, eyes, ears). Without a
/// detected person, of the largest face. `None` when that face has no
/// signature, so a bystander's face is never taken for the person's.
fn main_signature<'a>(
    faces: &[FaceView],
    signatures: &'a [Option<Vec<f32>>],
    main: Option<&MainPerson>,
) -> Option<&'a [f32]> {
    let holds = |f: &FaceView, k: &[f32; 3]| {
        let (mx, my) = (f.width * 0.2, f.height * 0.2);
        k[2] >= 0.3
            && (f.x - mx..=f.x + f.width + mx).contains(&k[0])
            && (f.y - my..=f.y + f.height + my).contains(&k[1])
    };
    faces
        .iter()
        .enumerate()
        .filter(|(_, f)| match main {
            Some(m) => m.keypoints.iter().take(5).any(|k| holds(f, k)),
            None => true,
        })
        .max_by(|a, b| (a.1.width * a.1.height).total_cmp(&(b.1.width * b.1.height)))
        .and_then(|(i, _)| signatures.get(i)?.as_deref())
}

/// Series and every photo's combined score, as last stored.
type Stored = (Vec<StoredSeries>, Vec<PhotoScore>);

/// Recomputes and stores series.
pub struct SeriesService {
    catalog: Arc<dyn PhotoCatalog>,
    settings: Arc<dyn SettingsStore>,
    events: Arc<dyn EventSink>,
    taste: TasteService,
    /// Critique scores as last computed (`critique_score`).
    critique_scores: Mutex<HashMap<PhotoId, f32>>,
    /// For RAW photos whose rating was raised by their potential: the
    /// rating and the potential (`critique_lift`).
    critique_lifts: Mutex<HashMap<PhotoId, (f32, f32)>>,
    /// Encodes the zero-shot subject prompts (set once at start-up).
    text: OnceLock<Arc<TextSearch>>,
    /// Embeddings of the subject prompts, once encoded.
    prompts: Mutex<Option<Arc<Vec<Embedding>>>>,
    /// The last stored series and scores; also serializes recomputes.
    last: Mutex<Option<Stored>>,
    notify: Mutex<Option<Sender<()>>>,
}

impl std::fmt::Debug for SeriesService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeriesService").finish_non_exhaustive()
    }
}

impl SeriesService {
    pub fn new(
        catalog: Arc<dyn PhotoCatalog>,
        settings: Arc<dyn SettingsStore>,
        events: Arc<dyn EventSink>,
    ) -> Self {
        Self {
            taste: TasteService::new(Arc::clone(&catalog)),
            critique_scores: Mutex::default(),
            critique_lifts: Mutex::default(),
            catalog,
            settings,
            events,
            text: OnceLock::new(),
            prompts: Mutex::new(None),
            last: Mutex::new(None),
            notify: Mutex::new(None),
        }
    }

    /// Lets series find animals: CLIP's text encoder compares photos with
    /// the subject prompts.
    pub fn set_text_encoder(&self, text: Arc<TextSearch>) {
        let _ = self.text.set(text);
    }

    /// The embeddings of the subject prompts, encoded once.
    fn subject_prompts(&self) -> Option<Arc<Vec<Embedding>>> {
        let mut cached = self.prompts.lock().expect("prompts lock");
        if cached.is_none() {
            let texts: Vec<&str> = SUBJECT_PROMPTS.iter().map(|(t, _)| *t).collect();
            *cached = self
                .text
                .get()
                .and_then(|t| t.encode_all(&texts))
                .map(Arc::new);
        }
        cached.clone()
    }

    /// The series as last stored (empty before the first recompute).
    pub fn stored_series(&self) -> Vec<StoredSeries> {
        self.last
            .lock()
            .expect("series lock")
            .as_ref()
            .map(|(series, _)| series.clone())
            .unwrap_or_default()
    }

    /// A photo's critique score (0–1, its rating's percentile among the
    /// library's critiques) as last computed; `None` without a critique or
    /// while critiques are off.
    pub fn critique_score(&self, id: PhotoId) -> Option<f32> {
        self.critique_scores
            .lock()
            .expect("critique scores lock")
            .get(&id)
            .copied()
    }

    /// A RAW photo's critique rating and the potential rating it was raised
    /// toward, as last computed; `None` when the potential did not raise it.
    pub fn critique_lift(&self, id: PhotoId) -> Option<(f32, f32)> {
        self.critique_lifts
            .lock()
            .expect("critique lifts lock")
            .get(&id)
            .copied()
    }

    /// The personal taste model, retrained by [`Self::recompute`].
    pub fn taste(&self) -> &TasteService {
        &self.taste
    }

    /// Recomputes series, their best photos and every photo's combined
    /// quality score now. Stores them and sends `series_changed` only when
    /// something changed. Returns the number of series.
    pub fn recompute(&self) -> Result<usize, CatalogError> {
        let mut last = self.last.lock().expect("series lock");
        let settings = self.settings.load_settings()?;
        let signatures: HashMap<PhotoId, _> = self
            .catalog
            .analysis_results(SimilarityAnalyzer::ID)?
            .into_iter()
            .filter_map(|(id, result)| Some((id, SimilarityAnalyzer::signature(&result)?)))
            .collect();
        let clip = self.catalog.analysis_results(ClipAnalyzer::ID)?;
        let embeddings: HashMap<PhotoId, Embedding> = clip
            .iter()
            .filter_map(|(id, result)| Some((*id, ClipAnalyzer::embedding(result)?)))
            .collect();
        let general: HashMap<PhotoId, f32> = clip
            .iter()
            .filter_map(|(id, result)| {
                Some((*id, aesthetic_score(ClipAnalyzer::aesthetic(result)?)))
            })
            .collect();
        let mut captured = self.catalog.capture_times()?;
        captured.sort_by_key(|(id, time)| (*time, *id));
        let order: Vec<PhotoId> = captured.iter().map(|(id, _)| *id).collect();
        let shared_times: HashMap<PhotoId, _> = captured
            .iter()
            .filter_map(|(id, time)| Some((*id, (*time)?)))
            .collect();
        let personal = self.taste.update_with(
            &order,
            &embeddings,
            settings.taste.shared.then_some(Shared {
                store: self.settings.as_ref(),
                captured: &shared_times,
            }),
        )?;
        let personal_weight = settings.taste.personal_weight as f32;
        let (critiques, lifts) = self.critique_scores(&settings)?;
        let critique_weight = settings.critic.score_weight as f32;
        let aesthetic: HashMap<PhotoId, f32> = embeddings
            .keys()
            .chain(critiques.keys())
            .collect::<HashSet<_>>()
            .into_iter()
            .filter_map(|id| {
                let p = personal.as_ref().and_then(|m| m.score(embeddings.get(id)?));
                let looks = blend(general.get(id).copied(), p, personal_weight);
                Some((
                    *id,
                    blend(looks, critiques.get(id).copied(), critique_weight)?,
                ))
            })
            .collect();
        let critique_of = critiques.clone();
        *self.critique_scores.lock().expect("critique scores lock") = critiques;
        *self.critique_lifts.lock().expect("critique lifts lock") = lifts;
        let face_results = self.catalog.analysis_results(FaceAnalyzer::ID)?;
        let face_signatures: HashMap<PhotoId, Vec<Option<Vec<f32>>>> = face_results
            .iter()
            .map(|(id, result)| (*id, signatures_of(result)))
            .collect();
        let found_faces: HashMap<PhotoId, Vec<FaceView>> = face_results
            .into_iter()
            .filter_map(|(id, result)| Some((id, faces_of(&result)?)))
            .collect();
        let faces: HashMap<PhotoId, FaceSignal> = found_faces
            .iter()
            .filter_map(|(id, f)| Some((*id, face_signal(f)?)))
            .collect();
        let face_counts: HashMap<PhotoId, u32> = found_faces
            .iter()
            .map(|(id, f)| (*id, f.len() as u32))
            .collect();
        let main_people: HashMap<PhotoId, MainPerson> = self
            .catalog
            .analysis_results(PoseAnalyzer::ID)?
            .into_iter()
            .filter_map(|(id, result)| Some((id, main_of(&result)?)))
            .collect();
        let people: HashMap<PhotoId, f32> =
            main_people.iter().map(|(id, p)| (*id, p.area)).collect();
        let prompts = if embeddings.is_empty() {
            None
        } else {
            self.subject_prompts()
        };
        let subject_of = |id: PhotoId| {
            let mut cues = SubjectCues {
                person_area: people.get(&id).copied(),
                face_px: found_faces.get(&id).and_then(|f| face_px(f)),
                ..SubjectCues::default()
            };
            if let (Some(p), Some(e)) = (&prompts, embeddings.get(&id)) {
                zero_shot_cues(e, p, &mut cues);
            }
            classify_subject(&cues)
        };
        let photos = self.catalog.series_photos()?;
        let facts: Vec<SeriesFacts> = photos
            .iter()
            .map(|p: &SeriesPhoto| SeriesFacts {
                input: SeriesInput {
                    id: p.id,
                    captured: p.captured,
                    signature: signatures.get(&p.id).copied(),
                    embedding: embeddings.get(&p.id),
                },
                gps: p.gps,
                exposure: p.exposure,
                subject: subject_of(p.id),
                pose: main_people.get(&p.id).and_then(MainPerson::signature),
                yaw: found_faces.get(&p.id).and_then(|f| head_yaw_of(f)),
                face: found_faces.get(&p.id).and_then(|f| {
                    main_signature(f, face_signatures.get(&p.id)?, main_people.get(&p.id))
                }),
            })
            .collect();
        let mut edits = Edits::default();
        for (id, level, edit) in self.catalog.series_edits()? {
            edits.set(level, id, edit);
        }
        let tree = build_tree(&facts, &edits, settings.series.hierarchy());
        let captured_at: HashMap<PhotoId, _> = photos.iter().map(|p| (p.id, p.captured)).collect();

        let scores: HashMap<PhotoId, TechnicalScores> = self
            .catalog
            .analysis_results(TechnicalAnalyzer::ID)?
            .into_iter()
            .filter_map(|(id, result)| Some((id, serde_json::from_value(result).ok()?)))
            .collect();
        let rejected: HashSet<PhotoId> = self.catalog.rejected_photos()?.into_iter().collect();
        let candidate = |id: PhotoId| Candidate {
            id,
            scores: scores.get(&id).copied(),
            rejected: rejected.contains(&id),
            aesthetic: aesthetic.get(&id).copied(),
            face: faces.get(&id).copied(),
        };
        let choices = self.catalog.best_choices()?;
        let weights = settings.ranking.weights();
        let series_count = tree.len();
        let series: Vec<StoredSeries> = tree
            .into_iter()
            .flat_map(|group| {
                let group_members: Vec<PhotoId> = group.photos().collect();
                let group_start = captured_at.get(&group.id).copied().flatten();
                let (candidate, choices) = (&candidate, &choices);
                group.leaves.into_iter().filter_map(move |leaf| {
                    let candidates: Vec<Candidate> =
                        leaf.members.iter().map(|id| candidate(*id)).collect();
                    let ranking = rank(&candidates, weights);
                    let (best, best_chosen) = best(&ranking, choices)?;
                    Some(StoredSeries {
                        group: group.id,
                        group_start,
                        group_members: group_members.clone(),
                        subject: leaf.subject,
                        pose: leaf.pose,
                        view: leaf.view,
                        tag: leaf.tag,
                        members: leaf.members,
                        ranking,
                        best,
                        best_chosen,
                    })
                })
            })
            .collect();
        let mut standing: HashMap<PhotoId, Standing> = HashMap::new();
        for s in series.iter().filter(|s| s.members.len() > 1) {
            for id in &s.members {
                standing.insert(*id, Standing::Other);
            }
            standing.insert(
                s.best,
                Standing::Best {
                    chosen: s.best_chosen,
                },
            );
        }
        let auto_pick = settings.auto_pick;
        let rejects = if auto_pick.suggest_rejects {
            suggest::suggested_rejects(&series, |id| Contender {
                scores: scores.get(&id).copied(),
                score: None,
                rejected: rejected.contains(&id),
                signature: signatures.get(&id).copied(),
            })
        } else {
            HashMap::new()
        };
        let mut qualities: Vec<PhotoScore> = scores
            .keys()
            .filter_map(|id| {
                let score = photo_quality(&candidate(*id))?;
                let eyes_closed = faces.get(id).and_then(|f| f.eyes_closed());
                Some(PhotoScore {
                    id: *id,
                    score,
                    aesthetic: aesthetic.get(id).copied(),
                    critique: critique_of.get(id).copied(),
                    eyes_closed,
                    faces: face_counts.get(id).copied().unwrap_or(0),
                    keeper: auto_pick.enabled
                        && is_keeper(
                            Some(score),
                            eyes_closed,
                            standing.get(id).copied().unwrap_or(Standing::Alone),
                            auto_pick.min_quality as f32,
                        ),
                    reject: rejects.get(id).copied(),
                })
            })
            .collect();
        qualities.sort_by_key(|s| s.id);

        let count = series_count;
        let (old_series, old_qualities) = match last.as_ref() {
            Some((s, q)) => (Some(s), Some(q)),
            None => (None, None),
        };
        let series_changed = old_series != Some(&series);
        let scores_changed = old_qualities != Some(&qualities);
        if series_changed {
            self.catalog.replace_series(&series)?;
        }
        if scores_changed {
            self.catalog.replace_scores(&qualities)?;
        }
        if series_changed || scores_changed {
            self.events.emit(&AppEvent::SeriesChanged(SeriesStatus {
                series: count,
                photos: series.iter().map(|s| s.members.len()).sum(),
                leaves: series.len(),
            }));
            *last = Some((series, qualities));
        }
        Ok(count)
    }

    /// The series `id` belongs to.
    pub fn view(&self, id: PhotoId) -> Result<SeriesView, CatalogError> {
        let edit_of = |level: EditLevel, edits: &[(PhotoId, EditLevel, SeriesEdit)]| {
            edits
                .iter()
                .find(|(p, l, _)| *p == id && *l == level)
                .map(|(_, _, e)| SeriesEditView::from(*e))
        };
        let edits = self.catalog.series_edits()?;
        let mut view = SeriesView {
            photo_id: id.0,
            series_id: None,
            photo_ids: Vec::new(),
            edit: edit_of(EditLevel::Group, &edits),
            pose_edit: edit_of(EditLevel::Pose, &edits),
            leaf_id: None,
            leaf_photo_ids: Vec::new(),
            subject: None,
            pose: None,
            view: None,
            settings_tag: None,
            best_photo_id: None,
            best_chosen: false,
            ranking: Vec::new(),
        };
        if let Some(leaf) = self.catalog.series_of(id)? {
            view.series_id = Some(leaf.group.0);
            view.photo_ids = leaf.group_members.iter().map(|p| p.0).collect();
            view.leaf_id = leaf.members.first().map(|p| p.0);
            view.leaf_photo_ids = leaf.members.iter().map(|p| p.0).collect();
            view.subject = Some(leaf.subject.into());
            view.pose = leaf.pose;
            view.view = Some(leaf.view);
            view.settings_tag = Some(leaf.tag.clone());
            view.best_photo_id = Some(leaf.best.0);
            view.best_chosen = leaf.best_chosen;
            view.ranking = leaf
                .ranking
                .iter()
                .map(|r| RankedView {
                    photo_id: r.id.0,
                    score: r.score,
                })
                .collect();
        }
        Ok(view)
    }

    /// Makes `id` the best photo of its series (or withdraws that choice)
    /// and recomputes right away.
    pub fn choose_best(&self, id: PhotoId, chosen: bool) -> Result<SeriesView, CatalogError> {
        self.catalog.set_best_choice(id, chosen)?;
        self.recompute()?;
        self.view(id)
    }

    /// Records a correction and recomputes right away.
    pub fn edit(
        &self,
        id: PhotoId,
        level: EditLevel,
        edit: Option<SeriesEdit>,
    ) -> Result<SeriesView, CatalogError> {
        self.catalog.set_series_edit(id, level, edit)?;
        self.recompute()?;
        self.view(id)
    }

    /// Asks for a recompute once things are quiet (after `start`).
    pub fn notify(&self) {
        if let Some(tx) = self.notify.lock().expect("notify lock").as_ref() {
            let _ = tx.send(());
        }
    }

    /// Stops the background worker (it exits once it has no sender).
    pub fn stop(&self) {
        *self.notify.lock().expect("notify lock") = None;
    }

    /// Recomputes once now and then whenever notified.
    pub fn start(self: &Arc<Self>) {
        let (tx, rx) = channel();
        *self.notify.lock().expect("notify lock") = Some(tx);
        let service = Arc::clone(self);
        std::thread::spawn(move || {
            let _ = service.recompute();
            worker(&service, &rx);
        });
    }
}

fn worker(service: &SeriesService, rx: &Receiver<()>) {
    while rx.recv().is_ok() {
        if !settle(rx, DEBOUNCE, MAX_WAIT) {
            return;
        }
        let _ = service.recompute();
    }
}

/// After a request, waits until no request came for `quiet`, or `max_wait`
/// passed. Returns `false` when the sender is gone.
pub(crate) fn settle(rx: &Receiver<()>, quiet: Duration, max_wait: Duration) -> bool {
    let deadline = Instant::now() + max_wait;
    loop {
        let wait = quiet.min(deadline.saturating_duration_since(Instant::now()));
        if wait.is_zero() {
            return true;
        }
        match rx.recv_timeout(wait) {
            Ok(()) => continue,
            Err(RecvTimeoutError::Timeout) => return true,
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}

mod critique;
mod suggest;

#[cfg(test)]
mod tests;
