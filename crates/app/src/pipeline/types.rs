//! Arguments, views and errors of the import pipeline's commands.

use super::*;

/// What the pipeline needs from the outside world.
pub struct PipelineDeps {
    pub store: Arc<dyn PipelineStore>,
    pub catalog: Arc<dyn PhotoCatalog>,
    pub settings: Arc<dyn SettingsStore>,
    pub fs: Arc<dyn FileSystem>,
    pub metadata: Arc<dyn MetadataReader>,
    pub geocoder: Arc<dyn ReverseGeocoder>,
    pub sidecars: Arc<dyn SidecarStore>,
    pub events: Arc<dyn EventSink>,
    pub watcher: Arc<dyn FolderWatcher>,
}

impl fmt::Debug for PipelineDeps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PipelineDeps").finish_non_exhaustive()
    }
}

/// The photo being worked on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ActiveJob {
    #[ts(type = "number")]
    pub job_id: i64,
    pub file_name: String,
    pub stage: JobStage,
}

/// Returned by `pipeline_status` and sent as `pipeline_progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PipelineStatus {
    /// Photos waiting (including the one being worked on).
    pub queued: usize,
    pub imported: usize,
    pub duplicates: usize,
    pub failed: usize,
    pub active: Option<ActiveJob>,
    /// Whether a source is being scanned.
    pub scanning: bool,
    /// Why importing is paused (for example no library folder).
    pub paused: Option<String>,
}

/// Which jobs to list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum JobFilter {
    #[default]
    All,
    /// Queued, reading or copying.
    Active,
    Imported,
    Duplicate,
    Failed,
}

impl JobFilter {
    pub(super) fn stages(self) -> Option<Vec<JobStage>> {
        match self {
            Self::All => None,
            Self::Active => Some(vec![JobStage::Queued, JobStage::Reading, JobStage::Copying]),
            Self::Imported => Some(vec![JobStage::Imported]),
            Self::Duplicate => Some(vec![JobStage::Duplicate]),
            Self::Failed => Some(vec![JobStage::Failed]),
        }
    }
}

/// A job, as the activity view shows it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct JobView {
    #[ts(type = "number")]
    pub id: i64,
    pub file_name: String,
    /// The primary file's full path in the source.
    pub source_path: String,
    /// Names of every file of the photo.
    pub files: Vec<String>,
    pub stage: JobStage,
    pub error: Option<String>,
    #[ts(type = "number | null")]
    pub photo_id: Option<i64>,
    /// UTC, ISO 8601.
    pub updated_at: String,
    /// For a failed photo, the stage it failed in (`reading` or `copying`).
    pub failed_stage: Option<JobStage>,
    /// For imported photos: whether the grid thumbnail exists.
    pub thumbnail: Option<bool>,
    /// For imported photos: analyses done and to do.
    pub analysis: Option<[usize; 2]>,
}

/// Arguments of `add_import_source`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AddSourceArgs {
    #[ts(type = "string")]
    pub path: PathBuf,
    /// Default true.
    #[ts(optional)]
    pub watch: Option<bool>,
    /// Whether to offer deleting the originals once imported; follows the
    /// setting by default (ADR-0017).
    #[ts(optional)]
    pub delete_originals: Option<crate::originals::OriginalsChoice>,
}

/// Arguments of commands acting on one source.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SourceArgs {
    #[ts(type = "number")]
    pub id: i64,
}

/// Arguments of `set_import_source_delete_originals`.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SourceOriginalsArgs {
    #[ts(type = "number")]
    pub id: i64,
    pub choice: crate::originals::OriginalsChoice,
}

/// Arguments of `delete_originals_plan`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct OriginalsPlanArgs {
    #[ts(type = "number")]
    pub source_id: i64,
}

/// Arguments of `delete_originals`.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct OriginalsArgs {
    #[ts(type = "number")]
    pub source_id: i64,
    /// From the plan the user confirmed.
    #[ts(type = "number")]
    pub through_job_id: i64,
}

/// Arguments of `set_import_source_watch`.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SourceWatchArgs {
    #[ts(type = "number")]
    pub id: i64,
    pub watch: bool,
}

/// Arguments of `scan_import_sources`.
#[derive(Debug, Clone, Copy, Default, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct ScanArgs {
    /// One source; default all of them.
    #[ts(optional, type = "number")]
    pub id: Option<i64>,
}

/// Arguments of `pipeline_jobs`.
#[derive(Debug, Clone, Copy, Default, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct JobsArgs {
    #[ts(optional)]
    pub filter: Option<JobFilter>,
    /// 1–500, default 100.
    #[ts(optional)]
    pub limit: Option<usize>,
    /// Jobs older than this id (paging).
    #[ts(optional, type = "number")]
    pub before: Option<i64>,
}

/// Arguments of `pipeline_log`.
#[derive(Debug, Clone, Copy, Default, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct LogArgs {
    /// Default `info` (everything).
    #[ts(optional)]
    pub min_level: Option<LogLevel>,
    /// 1–1000, default 200.
    #[ts(optional)]
    pub limit: Option<usize>,
    #[ts(optional, type = "number")]
    pub before: Option<i64>,
}

/// Arguments of `retry_failed_imports`.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct RetryArgs {
    /// Some failed jobs; default all.
    #[ts(optional, type = "number[]")]
    pub ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineError {
    Invalid(String),
    Catalog(CatalogError),
}

impl fmt::Display for PipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(m) => f.write_str(m),
            Self::Catalog(e) => e.fmt(f),
        }
    }
}
