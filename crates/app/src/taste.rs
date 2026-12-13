//! The personal aesthetic model (`docs/features/ai.rst`): learned from the
//! user's picks and rejects over the CLIP embeddings already stored, and
//! retrained with the series whenever those decisions change
//! (`core::taste`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use chrono::NaiveDateTime;
use picturesque_core::clip::Embedding;
use picturesque_core::hash::ContentHash;
use picturesque_core::photo::PhotoId;
use picturesque_core::taste::{MIN_EACH, TasteModel, train};
use serde::Serialize;
use ts_rs::TS;

use crate::ports::catalog::{CatalogError, PhotoCatalog};
use crate::ports::settings::{SettingsStore, TasteExample};

/// What the personal model knows (`taste_status`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TasteStatus {
    /// Picks and rejects with an embedding, which the model learns from.
    pub picks: usize,
    pub rejects: usize,
    /// How many of each are needed before anything is learned.
    pub needed: usize,
    /// Whether a model was learned.
    pub learned: bool,
    /// Cross-validated chance (0–1) that the model scores one of the
    /// user's picks above one of their rejects; `null` until learned.
    pub agreement: Option<f32>,
}

#[derive(Debug, Default)]
struct State {
    /// The open catalog's examples the model was trained on, in capture
    /// order.
    labels: Vec<(PhotoId, bool)>,
    /// Whether the model also learned from other folders' examples.
    shared: bool,
    /// The content hash of each of `labels`' photos, when `shared`.
    hashes: Vec<(PhotoId, ContentHash)>,
    /// Examples the model learned from.
    picks: usize,
    rejects: usize,
    model: Option<Arc<TasteModel>>,
}

/// Embeddings with their decision (`true` = pick), and the content hash of
/// each of the open catalog's photos among them.
type Examples = (Vec<(Embedding, bool)>, Vec<(PhotoId, ContentHash)>);

/// Where examples are kept across folders, and when photos were taken.
#[derive(Clone, Copy)]
pub struct Shared<'a> {
    pub store: &'a dyn SettingsStore,
    pub captured: &'a HashMap<PhotoId, NaiveDateTime>,
}

/// Keeps the personal model in step with the user's decisions.
pub struct TasteService {
    catalog: Arc<dyn PhotoCatalog>,
    state: Mutex<Option<State>>,
}

impl std::fmt::Debug for Shared<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for TasteService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TasteService").finish_non_exhaustive()
    }
}

impl TasteService {
    pub fn new(catalog: Arc<dyn PhotoCatalog>) -> Self {
        Self {
            catalog,
            state: Mutex::new(None),
        }
    }

    /// Retrains from the open catalog's picks and rejects if they changed
    /// since the last training. `order` lists photos in capture order.
    pub fn update(
        &self,
        order: &[PhotoId],
        embeddings: &HashMap<PhotoId, Embedding>,
    ) -> Result<Option<Arc<TasteModel>>, CatalogError> {
        self.update_with(order, embeddings, None)
    }

    /// Like [`update`](Self::update); with `shared`, the examples of every
    /// folder and the library count, not only the open one's (#298).
    pub fn update_with(
        &self,
        order: &[PhotoId],
        embeddings: &HashMap<PhotoId, Embedding>,
        shared: Option<Shared<'_>>,
    ) -> Result<Option<Arc<TasteModel>>, CatalogError> {
        let mut flags: HashMap<PhotoId, bool> = HashMap::new();
        flags.extend(
            self.catalog
                .picked_photos()?
                .into_iter()
                .map(|id| (id, true)),
        );
        flags.extend(
            self.catalog
                .rejected_photos()?
                .into_iter()
                .map(|id| (id, false)),
        );
        let labels: Vec<(PhotoId, bool)> = order
            .iter()
            .filter(|id| embeddings.contains_key(id))
            .filter_map(|id| Some((*id, *flags.get(id)?)))
            .collect();

        let mut state = self.state.lock().expect("taste lock");
        if let Some(s) = state.as_ref()
            && s.labels == labels
            && s.shared == shared.is_some()
        {
            return Ok(s.model.clone());
        }
        let (examples, hashes): Examples = match &shared {
            None => (
                labels
                    .iter()
                    .map(|(id, picked)| (embeddings[id].clone(), *picked))
                    .collect(),
                Vec::new(),
            ),
            Some(shared) => self.shared_examples(&labels, embeddings, shared, state.as_ref())?,
        };
        let refs: Vec<(&Embedding, bool)> = examples.iter().map(|(e, p)| (e, *p)).collect();
        let model = train(&refs).map(Arc::new);
        let picks = examples.iter().filter(|(_, p)| *p).count();
        *state = Some(State {
            labels,
            shared: shared.is_some(),
            hashes,
            picks,
            rejects: examples.len() - picks,
            model: model.clone(),
        });
        Ok(model)
    }

    /// Records the open catalog's examples in the shared store, forgets the
    /// ones it no longer has, and returns everything the store knows (and
    /// the open catalog's examples, should the store keep none), oldest
    /// photo first, with the hashes of the open catalog's photos.
    fn shared_examples(
        &self,
        labels: &[(PhotoId, bool)],
        embeddings: &HashMap<PhotoId, Embedding>,
        shared: &Shared<'_>,
        previous: Option<&State>,
    ) -> Result<Examples, CatalogError> {
        let mut mine: Vec<TasteExample> = Vec::with_capacity(labels.len());
        let mut hashes: Vec<(PhotoId, ContentHash)> = Vec::with_capacity(labels.len());
        for (id, picked) in labels {
            let Some(photo) = self.catalog.photo(*id)? else {
                continue;
            };
            let hash = photo.assets.primary().hash;
            hashes.push((*id, hash));
            mine.push(TasteExample {
                hash,
                embedding: embeddings[id].clone(),
                picked: *picked,
                captured: shared.captured.get(id).map(|t| t.and_utc().timestamp()),
            });
        }
        // Decisions the user took back since the last training.
        let kept: HashSet<ContentHash> = hashes.iter().map(|(_, h)| *h).collect();
        let forget: Vec<ContentHash> = previous
            .filter(|s| s.shared)
            .into_iter()
            .flat_map(|s| s.hashes.iter().map(|(_, h)| *h))
            .filter(|h| !kept.contains(h))
            .collect();
        shared.store.sync_taste_examples(&mine, &forget)?;

        let mut all = shared.store.taste_examples()?;
        let known: HashSet<ContentHash> = all.iter().map(|e| e.hash).collect();
        all.extend(mine.into_iter().filter(|e| !known.contains(&e.hash)));
        all.sort_by_key(|e| (e.captured.unwrap_or(i64::MIN), *e.hash.as_bytes()));
        Ok((
            all.into_iter().map(|e| (e.embedding, e.picked)).collect(),
            hashes,
        ))
    }

    /// The model as last trained.
    pub fn model(&self) -> Option<Arc<TasteModel>> {
        self.state
            .lock()
            .expect("taste lock")
            .as_ref()
            .and_then(|s| s.model.clone())
    }

    pub fn status(&self) -> TasteStatus {
        let state = self.state.lock().expect("taste lock");
        let (picks, rejects) = state.as_ref().map_or((0, 0), |s| (s.picks, s.rejects));
        let model = state.as_ref().and_then(|s| s.model.as_ref());
        TasteStatus {
            picks,
            rejects,
            needed: MIN_EACH,
            learned: model.is_some(),
            agreement: model.map(|m| m.agreement),
        }
    }
}

#[cfg(test)]
mod tests {
    use picturesque_core::decision::{Decision, Flag, Rating};
    use picturesque_core::media::MediaFormat;
    use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets};

    use super::*;
    use crate::testing::{MemoryCatalog, fake_hash};

    /// Photos 1..=n whose embeddings lean towards the first axis when even.
    fn library(
        n: usize,
    ) -> (
        Arc<MemoryCatalog>,
        Vec<PhotoId>,
        HashMap<PhotoId, Embedding>,
    ) {
        library_from(0, n)
    }

    /// Like [`library`], with files numbered from `first`, so two
    /// libraries hold different photos.
    fn library_from(
        first: usize,
        n: usize,
    ) -> (
        Arc<MemoryCatalog>,
        Vec<PhotoId>,
        HashMap<PhotoId, Embedding>,
    ) {
        let catalog = Arc::new(MemoryCatalog::default());
        let mut order = Vec::new();
        let mut embeddings = HashMap::new();
        for i in first..first + n {
            let id = catalog
                .insert_photo(&NewPhoto {
                    metadata: Default::default(),
                    assets: PhotoAssets::new(vec![Asset {
                        format: MediaFormat::Jpeg,
                        path: format!("{i}.jpg").into(),
                        size: 1,
                        hash: fake_hash(format!("{i}").as_bytes()),
                    }])
                    .unwrap(),
                })
                .unwrap();
            let lean = if id.0 % 2 == 0 { 1.0 } else { -1.0 };
            let raw: Vec<f32> = (0..16)
                .map(|d| {
                    if d == 0 {
                        lean
                    } else {
                        ((i * 7 + d * 13) % 11) as f32 / 10.0
                    }
                })
                .collect();
            embeddings.insert(id, Embedding::new(&raw).unwrap());
            order.push(id);
        }
        (catalog, order, embeddings)
    }

    fn flag(catalog: &MemoryCatalog, id: PhotoId, flag: Flag) {
        catalog
            .set_decision(
                id,
                Decision {
                    flag,
                    rating: Rating::new(0).unwrap(),
                },
            )
            .unwrap();
    }

    #[test]
    fn learns_once_there_are_enough_picks_and_rejects() {
        let (catalog, order, embeddings) = library(40);
        let taste = TasteService::new(catalog.clone());
        for id in &order[..10] {
            flag(
                &catalog,
                *id,
                if id.0 % 2 == 0 {
                    Flag::Pick
                } else {
                    Flag::Reject
                },
            );
        }
        assert!(taste.update(&order, &embeddings).unwrap().is_none());
        assert_eq!(
            taste.status(),
            TasteStatus {
                picks: 5,
                rejects: 5,
                needed: MIN_EACH,
                learned: false,
                agreement: None,
            }
        );

        for id in &order[10..] {
            flag(
                &catalog,
                *id,
                if id.0 % 2 == 0 {
                    Flag::Pick
                } else {
                    Flag::Reject
                },
            );
        }
        let model = taste.update(&order, &embeddings).unwrap().expect("learned");
        let status = taste.status();
        assert_eq!(
            (status.picks, status.rejects, status.learned),
            (20, 20, true)
        );
        assert!(status.agreement.unwrap() > 0.9);
        assert!(
            model.score(&embeddings[&PhotoId(2)]).unwrap()
                > model.score(&embeddings[&PhotoId(3)]).unwrap()
        );
    }

    #[test]
    fn retrains_only_when_decisions_change() {
        let (catalog, order, embeddings) = library(40);
        let taste = TasteService::new(catalog.clone());
        for id in &order {
            flag(
                &catalog,
                *id,
                if id.0 % 2 == 0 {
                    Flag::Pick
                } else {
                    Flag::Reject
                },
            );
        }
        let first = taste.update(&order, &embeddings).unwrap().unwrap();
        let same = taste.update(&order, &embeddings).unwrap().unwrap();
        assert!(Arc::ptr_eq(&first, &same));

        flag(&catalog, order[0], Flag::Unflagged);
        let changed = taste.update(&order, &embeddings).unwrap().unwrap();
        assert!(!Arc::ptr_eq(&first, &changed));
        assert_eq!(taste.status().picks + taste.status().rejects, 39);
    }

    #[test]
    fn photos_without_embeddings_are_not_examples() {
        let (catalog, order, mut embeddings) = library(40);
        for id in &order {
            flag(
                &catalog,
                *id,
                if id.0 % 2 == 0 {
                    Flag::Pick
                } else {
                    Flag::Reject
                },
            );
        }
        embeddings.retain(|id, _| id.0 <= 10);
        let taste = TasteService::new(catalog);
        assert!(taste.update(&order, &embeddings).unwrap().is_none());
        assert_eq!(taste.status().picks + taste.status().rejects, 10);
    }

    /// The main catalog's store, shared by every folder.
    #[derive(Default)]
    struct SharedStore(Mutex<Vec<TasteExample>>);

    impl SettingsStore for SharedStore {
        fn load_settings(&self) -> Result<crate::settings::Settings, CatalogError> {
            Ok(Default::default())
        }

        fn save_settings(&self, _: &crate::settings::Settings) -> Result<(), CatalogError> {
            Ok(())
        }

        fn taste_examples(&self) -> Result<Vec<TasteExample>, CatalogError> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn sync_taste_examples(
            &self,
            examples: &[TasteExample],
            forget: &[ContentHash],
        ) -> Result<(), CatalogError> {
            let mut all = self.0.lock().unwrap();
            for e in examples {
                all.retain(|x| x.hash != e.hash);
                all.push(e.clone());
            }
            all.retain(|x| !forget.contains(&x.hash));
            Ok(())
        }
    }

    /// Decides every even photo a pick and every odd one a reject.
    fn decide(catalog: &MemoryCatalog, ids: &[PhotoId]) {
        for id in ids {
            let f = if id.0 % 2 == 0 {
                Flag::Pick
            } else {
                Flag::Reject
            };
            flag(catalog, *id, f);
        }
    }

    fn shared<'a>(
        store: &'a SharedStore,
        times: &'a HashMap<PhotoId, NaiveDateTime>,
    ) -> Option<Shared<'a>> {
        Some(Shared {
            store,
            captured: times,
        })
    }

    #[test]
    fn a_new_folder_starts_from_what_earlier_folders_taught() {
        let store = SharedStore::default();
        let times = HashMap::new();

        // The first folder has plenty of decisions.
        let (first, order, embeddings) = library_from(0, 30);
        decide(&first, &order);
        let taste = TasteService::new(first.clone());
        assert!(
            taste
                .update_with(&order, &embeddings, shared(&store, &times))
                .unwrap()
                .is_some()
        );

        // The next folder has too few to learn from alone ...
        let (second, order, embeddings) = library_from(100, 12);
        decide(&second, &order[..6]);
        let alone = TasteService::new(second.clone());
        assert!(alone.update(&order, &embeddings).unwrap().is_none());

        // ... but not when it also learns from the first.
        let taste = TasteService::new(second.clone());
        let model = taste
            .update_with(&order, &embeddings, shared(&store, &times))
            .unwrap()
            .expect("learned from both folders");
        let status = taste.status();
        assert_eq!((status.picks, status.rejects), (18, 18));
        assert!(
            model.score(&embeddings[&PhotoId(2)]).unwrap()
                > model.score(&embeddings[&PhotoId(3)]).unwrap()
        );
        // Nothing about the photos is kept but their embeddings.
        assert_eq!(store.0.lock().unwrap().len(), 36);
    }

    #[test]
    fn a_decision_taken_back_is_forgotten_everywhere() {
        let store = SharedStore::default();
        let times = HashMap::new();
        let (catalog, order, embeddings) = library_from(0, 20);
        decide(&catalog, &order);
        let taste = TasteService::new(catalog.clone());
        taste
            .update_with(&order, &embeddings, shared(&store, &times))
            .unwrap();
        assert_eq!(store.0.lock().unwrap().len(), 20);

        catalog
            .set_decision(PhotoId(2), Decision::default())
            .unwrap();
        taste
            .update_with(&order, &embeddings, shared(&store, &times))
            .unwrap();
        assert_eq!(store.0.lock().unwrap().len(), 19);
        assert_eq!(taste.status().picks, 9);
    }

    #[test]
    fn without_sharing_nothing_is_stored() {
        let store = SharedStore::default();
        let (catalog, order, embeddings) = library_from(0, 20);
        decide(&catalog, &order);
        let taste = TasteService::new(catalog);
        assert!(taste.update(&order, &embeddings).unwrap().is_some());
        assert!(store.0.lock().unwrap().is_empty());
    }
}
