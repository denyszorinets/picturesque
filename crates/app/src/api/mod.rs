//! The command API shared by every transport.
//!
//! The UI calls commands by name with JSON arguments. The Tauri shell and
//! the development HTTP server both forward those calls to [`Api::call`],
//! so behaviour is defined once (ADR-0010).

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::ai::AiService;
use crate::analysis::clip::{AestheticView, ClipAnalyzer};
use crate::analysis::faces::FaceAnalyzer;
use crate::analysis::pose::PoseAnalyzer;
use crate::analysis::technical::{QualityView, TechnicalAnalyzer};
use crate::analysis::{AnalysisService, Analyzer, PrioritizeArgs, ReanalyzeArgs, ReanalyzeResult};
use crate::embeddings::{DEFAULT_LIMIT, EmbeddingIndex, MAX_LIMIT, SimilarArgs};
use crate::explain::{self, SeriesPlace, Signals};
use crate::export::{ExportArgs, ExportError, ExportService};
use crate::hooks::EventHooks;
use crate::info;
use crate::library::{
    DecisionView, FacetsArgs, PhotoArgs, PhotoDetail, PhotoQuery, SetDecisionsArgs,
};
use crate::models::{ModelArgs, ModelError, ModelService};
use crate::originals::OriginalsChoice;
use crate::people::{
    MergePeopleArgs, PeopleArgs, PeopleService, RenamePersonArgs, UnmergePersonArgs,
};
use crate::pipeline::{
    AddSourceArgs, ImportPipeline, JobsArgs, LogArgs, OriginalsArgs, OriginalsPlanArgs,
    PipelineDeps, PipelineError, RetryArgs, ScanArgs, SourceArgs, SourceOriginalsArgs,
    SourceWatchArgs,
};
use crate::ports::catalog::{AnalyzerId, PhotoCatalog};
use crate::ports::events::EventSink;
use crate::ports::fs::FileSystem;
use crate::ports::geocoder::ReverseGeocoder;
use crate::ports::images::ImageDecoder;
use crate::ports::inference::InferenceEngine;
use crate::ports::metadata::MetadataReader;
use crate::ports::models::{ModelSpec, ModelStore};
use crate::ports::pipeline::LogLevel;
use crate::ports::pipeline::PipelineStore;
use crate::ports::pixels::PixelLoader;
use crate::ports::settings::SettingsStore;
use crate::ports::sidecars::SidecarStore;
use crate::rejects::{RejectsError, RejectsService, UndoRejectMoveArgs};
use crate::search::{DEFAULT_LIMIT as SEARCH_LIMIT, SearchArgs, SearchError, TextSearch};
use crate::series::{ChooseBestArgs, EditSeriesArgs, SeriesService};
use crate::settings::{DeleteAfterImport, SettingsError, SettingsService, SettingsUpdate};
use crate::sidecars::SidecarService;
use crate::templates::{self, PreviewTemplateArgs};
use crate::thumbnails::{ImageSize, ThumbnailError, ThumbnailService};
use picturesque_core::photo::{PairView, PhotoId};
use picturesque_core::ranking::Candidate;

mod commands;
mod errors;
mod setup;
#[cfg(test)]
mod tests;

use commands::{ai, general, import, library, output};
use errors::*;
pub use errors::{ApiError, ApiErrorCode};
use setup::analysis_workers;

/// Infrastructure the use cases run on, built by the entry point (desktop
/// shell or development server).
#[derive(Clone)]
pub struct AppContext {
    pub settings_store: Arc<dyn SettingsStore>,
    pub catalog: Arc<dyn PhotoCatalog>,
    pub fs: Arc<dyn FileSystem>,
    pub metadata: Arc<dyn MetadataReader>,
    pub geocoder: Arc<dyn ReverseGeocoder>,
    pub events: Arc<dyn EventSink>,
    pub decoder: Arc<dyn ImageDecoder>,
    /// Folder for cached thumbnails and previews.
    pub cache_dir: PathBuf,
    pub sidecars: Arc<dyn SidecarStore>,
    pub pixels: Arc<dyn PixelLoader>,
    /// Analyses run in the background over every photo.
    pub analyzers: Vec<Arc<dyn Analyzer>>,
    /// Runs local AI models.
    pub inference: Arc<dyn InferenceEngine>,
    /// Models the app offers for download (`models::catalog()`).
    pub models: Vec<ModelSpec>,
    /// Where downloaded models are kept.
    pub model_store: Arc<dyn ModelStore>,
    /// Faces grouped into people (usually the catalog).
    pub people_store: Arc<dyn crate::ports::people::PeopleStore>,
    /// Import sources, jobs and the pipeline log (usually the catalog).
    pub pipeline_store: Arc<dyn PipelineStore>,
    /// Change notifications for watched import folders.
    pub watcher: Arc<dyn crate::ports::watcher::FolderWatcher>,
    /// The vision-language model server for critiques (ADR-0016).
    pub critic: Arc<dyn crate::ports::critic::Critic>,
    /// Whether the computer runs on battery (the background critic waits).
    pub power: Arc<dyn crate::ports::power::PowerSource>,
}

impl fmt::Debug for AppContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppContext").finish_non_exhaustive()
    }
}

/// What analysis says about one photo (`get_photo`).
struct Analyzed {
    quality: Option<QualityView>,
    aesthetic: Option<AestheticView>,
    /// How well the photo matches the user's taste, once learned.
    taste: Option<f32>,
    /// The critique's percentile among the library's critiques.
    critique: Option<f32>,
    /// The critique rating and potential of a RAW photo raised by it.
    raw_potential: Option<(f32, f32)>,
    faces: Option<Vec<crate::analysis::faces::FaceView>>,
    score: Option<f32>,
}

impl Analyzed {
    fn signals(&self) -> Signals<'_> {
        Signals {
            quality: self.quality.as_ref(),
            aesthetic: self.aesthetic.as_ref(),
            taste: self.taste,
            critique: self.critique,
            raw_potential: self.raw_potential,
            faces: self.faces.as_deref(),
        }
    }
}

/// Entry point for UI commands.
///
/// `call` is synchronous; transports run it on a blocking thread so use
/// cases can do file and database I/O directly.
pub struct Api {
    settings: SettingsService,
    thumbnails: Arc<ThumbnailService>,
    catalog: Arc<dyn PhotoCatalog>,
    sidecars: Arc<SidecarService>,
    analysis: Arc<AnalysisService>,
    series: Arc<SeriesService>,
    people: Arc<PeopleService>,
    ai: AiService,
    critic: Arc<crate::critic::CritiqueService>,
    background_critic: Arc<crate::critic::background::BackgroundCritic>,
    activity: Arc<crate::critic::background::Activity>,
    models: Arc<ModelService>,
    embeddings: Arc<EmbeddingIndex>,
    search: Arc<TextSearch>,
    rejects: RejectsService,
    reject_delete: Arc<crate::reject_delete::RejectDeleteService>,
    export: Arc<ExportService>,
    pipeline: Arc<ImportPipeline>,
    finish: crate::finish::FinishService,
    clear: crate::clear::ClearService,
    originals: Arc<crate::originals::OriginalsService>,
}

impl fmt::Debug for Api {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Api").finish_non_exhaustive()
    }
}

impl Api {
    /// A photo's current analysis results, read for display.
    /// Frees the originals of photos imported before a folder began to
    /// delete right after each import. Runs on its own thread: it reads and
    /// hashes files.
    fn clear_leftover_originals(&self) {
        let pipeline = Arc::clone(&self.pipeline);
        std::thread::spawn(move || {
            pipeline.delete_leftover_originals();
        });
    }

    fn analyzed(&self, id: PhotoId) -> Result<Analyzed, ApiError> {
        let results = self.catalog.analysis(id).map_err(catalog_error)?;
        let current = |analyzer: AnalyzerId| {
            results
                .iter()
                .find(|(name, version, _)| *name == analyzer.name && *version == analyzer.version)
                .map(|(_, _, result)| result)
        };
        let quality = current(TechnicalAnalyzer::ID).and_then(QualityView::from_result);
        let aesthetic = current(ClipAnalyzer::ID).and_then(AestheticView::from_result);
        let taste = current(ClipAnalyzer::ID)
            .and_then(ClipAnalyzer::embedding)
            .and_then(|e| self.series.taste().model()?.score(&e));
        let settings = self.settings.get().map_err(settings_error)?;
        let personal_weight = settings.taste.personal_weight;
        let critique = self.series.critique_score(id);
        let raw_potential = self.series.critique_lift(id);
        let faces = current(FaceAnalyzer::ID).and_then(crate::analysis::faces::faces);
        let score = picturesque_core::ranking::photo_quality(&Candidate {
            id,
            scores: current(TechnicalAnalyzer::ID)
                .and_then(|r| serde_json::from_value(r.clone()).ok()),
            rejected: false,
            aesthetic: picturesque_core::taste::blend(
                picturesque_core::taste::blend(
                    aesthetic.map(|a| a.score),
                    taste,
                    personal_weight as f32,
                ),
                critique,
                settings.critic.score_weight as f32,
            ),
            face: faces.as_deref().and_then(crate::analysis::faces::signal),
        });
        Ok(Analyzed {
            quality,
            aesthetic,
            taste,
            critique,
            raw_potential,
            faces,
            score,
        })
    }

    /// Starts background work that should run while the app is open:
    /// generating missing thumbnails, writing sidecars and analyzing
    /// photos. Called by entry points, not tests.
    pub fn start_background_work(&self) {
        self.thumbnails.prefill_in_background();
        self.sidecars.start();
        self.analysis.start(analysis_workers());
        self.series.start();
        self.people.start();
        self.pipeline.start();
        self.background_critic.start();
    }

    /// Writes pending sidecars and stops all background work, before the
    /// `Api` is replaced by another session's (ADR-0013). Work in progress
    /// finishes its current step; the catalog stays consistent.
    pub fn shutdown(&self) {
        self.sidecars.stop();
        self.pipeline.stop();
        self.analysis.stop();
        self.series.stop();
        self.people.stop();
        self.thumbnails.stop();
        self.background_critic.stop();
    }

    /// Scans every import source and imports what it finds, on the calling
    /// thread (tests and tools). Returns the number of photos processed.
    pub fn run_imports(&self) -> usize {
        self.pipeline.resume();
        self.pipeline
            .scan_now(&std::collections::HashSet::from([None]));
        let imported = self.pipeline.run_until_idle();
        self.thumbnails.wait_for_prefill();
        imported
    }

    /// Waits for background thumbnail generation (tests and tools).
    pub fn wait_for_thumbnails(&self) {
        self.thumbnails.wait_for_prefill();
    }

    /// The series service (tests).
    #[cfg(test)]
    pub(crate) fn series_service(&self) -> &Arc<SeriesService> {
        &self.series
    }

    /// The background critic (tests).
    #[cfg(test)]
    pub(crate) fn background_critic(&self) -> &crate::critic::background::BackgroundCritic {
        &self.background_critic
    }

    /// The critique service (tests).
    #[cfg(test)]
    pub(crate) fn critique_service(&self) -> &crate::critic::CritiqueService {
        &self.critic
    }

    /// When the user was last active (tests).
    #[cfg(test)]
    pub(crate) fn activity(&self) -> &crate::critic::background::Activity {
        &self.activity
    }

    /// Recomputes series now (tests and tools).
    pub fn recompute_series(&self) -> Result<usize, ApiError> {
        self.series.recompute().map_err(catalog_error)
    }

    /// Groups faces into people now (tests and tools).
    pub fn regroup_people(&self) -> Result<usize, ApiError> {
        self.people.regroup().map_err(catalog_error)
    }

    /// Runs all pending analysis on the calling thread (tests and tools).
    pub fn run_analysis(&self) -> usize {
        self.analysis.run_until_idle()
    }

    /// Writes pending XMP sidecars now (tests and shutdown).
    pub fn flush_sidecars(&self) -> crate::sidecars::FlushReport {
        self.sidecars.flush()
    }

    /// Resolves an image request path `{size}/{photo_id}[/{view}]` (as used
    /// by the `picturesque://` protocol and `/api/images/`) to the cached
    /// file. `view` is `image` or `raw`, the file of a RAW+JPEG pair to show;
    /// without it, the `pair_view` setting decides.
    pub fn image_request(&self, path: &str) -> Result<PathBuf, ApiError> {
        let invalid = || {
            ApiError::new(
                ApiErrorCode::InvalidArguments,
                format!("invalid image path `{path}`"),
            )
        };
        let mut parts = path.trim_matches('/').split('/');
        let (Some(size), Some(id), view, None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(invalid());
        };
        let size = ImageSize::from_name(size).ok_or_else(invalid)?;
        let id: i64 = id.parse().map_err(|_| invalid())?;
        let view = view
            .map(|v| PairView::from_name(v).ok_or_else(invalid))
            .transpose()?;
        self.image_path(id, size, view)
    }

    /// Path of a photo's cached image, generating it if needed. Images are
    /// served as files by each transport rather than through JSON. `view`
    /// defaults to the `pair_view` setting.
    pub fn image_path(
        &self,
        photo_id: i64,
        size: ImageSize,
        view: Option<PairView>,
    ) -> Result<PathBuf, ApiError> {
        let view = match view {
            Some(view) => Ok(view),
            None => self.thumbnails.pair_view(),
        };
        view.and_then(|view| self.thumbnails.image(PhotoId(photo_id), size, view))
            .map_err(|e| match e {
                ThumbnailError::NotFound(_) => ApiError::new(ApiErrorCode::NotFound, e.to_string()),
                ThumbnailError::NoLibrary => {
                    ApiError::new(ApiErrorCode::InvalidArguments, e.to_string())
                }
                ThumbnailError::Decode(_) | ThumbnailError::Storage(_) => {
                    ApiError::internal(e.to_string())
                }
            })
    }

    /// Applies decision changes. Everything is validated first, so an
    /// invalid change (bad rating, unknown photo) changes nothing.
    fn set_decisions(
        &self,
        changes: &[crate::library::DecisionChange],
    ) -> Result<Vec<DecisionView>, ApiError> {
        use picturesque_core::decision::{Decision, Rating};
        let mut planned = Vec::with_capacity(changes.len());
        for change in changes {
            let id = PhotoId(change.photo_id);
            if self.catalog.photo(id).map_err(catalog_error)?.is_none() {
                return Err(ApiError::new(
                    ApiErrorCode::NotFound,
                    format!("There is no photo {}.", change.photo_id),
                ));
            }
            let current = self.catalog.decision(id).map_err(catalog_error)?;
            let rating = match change.rating {
                Some(stars) => Rating::new(stars).ok_or_else(|| {
                    ApiError::new(
                        ApiErrorCode::InvalidArguments,
                        format!("A rating must be 0-5, got {stars}."),
                    )
                })?,
                None => current.rating,
            };
            planned.push((
                id,
                Decision {
                    flag: change.flag.unwrap_or(current.flag),
                    rating,
                },
            ));
        }
        planned
            .into_iter()
            .map(|(id, decision)| {
                self.catalog
                    .set_decision(id, decision)
                    .map_err(catalog_error)?;
                Ok(DecisionView {
                    photo_id: id.0,
                    flag: decision.flag,
                    rating: decision.rating.stars(),
                })
            })
            .collect()
    }

    fn require_photo(&self, photo_id: i64) -> Result<(), ApiError> {
        match self
            .catalog
            .photo(PhotoId(photo_id))
            .map_err(catalog_error)?
        {
            Some(_) => Ok(()),
            None => Err(ApiError::new(
                ApiErrorCode::NotFound,
                format!("There is no photo {photo_id}."),
            )),
        }
    }

    /// Runs `command` with JSON `args` and returns its JSON result.
    pub fn call(&self, command: &str, args: Value) -> Result<Value, ApiError> {
        type Group = fn(&Api, &str, Value) -> Result<Value, ApiError>;
        let groups: [(&[&str], Group); 5] = [
            (general::COMMANDS, Api::general_command),
            (library::COMMANDS, Api::library_command),
            (import::COMMANDS, Api::import_command),
            (output::COMMANDS, Api::output_command),
            (ai::COMMANDS, Api::ai_command),
        ];
        match groups.iter().find(|(names, _)| names.contains(&command)) {
            Some((_, run)) => run(self, command, args),
            None => Err(unknown_command(command)),
        }
    }
}

/// Arguments of `critique_photo`.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CritiqueArgs {
    #[ts(type = "number")]
    pub photo_id: i64,
    /// Ask the model again even if a critique is stored.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub refresh: bool,
}
