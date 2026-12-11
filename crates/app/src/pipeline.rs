//! The continuous import pipeline (ADR-0012, `docs/features/import.rst`).
//!
//! Folders are added once as *sources*. Scanning a source records every
//! photo it holds as a *job*; a worker takes the jobs one at a time:
//!
//! 1. **read**: metadata, place, an existing sidecar decision;
//! 2. **duplicate check**: a photo whose RAW or image is already in the
//!    library is not copied;
//! 3. **copy**: every file is copied through a temporary file, verified by
//!    hash and renamed into place, all or nothing per photo (ADR-0008);
//! 4. **catalogued**: the photo appears in the library right away;
//!    thumbnails, analysis and series follow in the background.
//!
//! Jobs live in the catalog, so after a restart the queue continues where
//! it stopped. Unchanged photos are not imported again when a source is
//! rescanned. Every step is written to the pipeline log.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant, UNIX_EPOCH};

use picturesque_core::grouping::base_name;
use picturesque_core::hash::ContentHash;
use picturesque_core::media::{AssetRole, MediaFormat};
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets, PhotoId};
use picturesque_core::template::{PathTemplate, TemplateValues, unique_stem};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::originals::AfterImport;
use crate::ports::catalog::{CatalogError, PhotoCatalog};
use crate::ports::events::{AppEvent, EventSink};
use crate::ports::fs::FileSystem;
use crate::ports::geocoder::ReverseGeocoder;
use crate::ports::metadata::MetadataReader;
use crate::ports::pipeline::{
    ImportSource, Job, JobFile, JobStage, LogEntry, LogLevel, PipelineStore,
};
use crate::ports::settings::SettingsStore;
use crate::ports::sidecars::SidecarStore;
use crate::ports::watcher::FolderWatcher;
use crate::scan::{SourcePhoto, scan_sources};

mod copy;
mod read;
mod schedule;

use copy::{PlannedFile, copy_file};
use read::{Readers, read_one};
use schedule::Schedule;

/// Log entries kept.
type AfterImportHook = Arc<dyn Fn(i64) -> AfterImport + Send + Sync>;

const LOG_KEEP: usize = 20_000;
/// While paused (no usable library folder, a disk full), how often to
/// look again.
const PAUSE_RETRY: Duration = Duration::from_secs(10);
/// Space left free on the library disk beyond a photo's own files, so the
/// system, the catalog and thumbnails keep working.
const SPACE_RESERVE: u64 = 256 * 1024 * 1024;
const LIBRARY_FULL: &str = "the library disk is full; importing continues when space is freed";
const CATALOG_FULL: &str =
    "the disk holding the catalog is full; importing continues when space is freed";
/// How often progress is sent while photos are being imported.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

impl From<CatalogError> for PipelineError {
    fn from(e: CatalogError) -> Self {
        Self::Catalog(e)
    }
}

/// What the background threads share.
#[derive(Default)]
struct Shared {
    /// Sources to scan (`None` in the set means all).
    scan_requests: HashSet<Option<i64>>,
    /// Set when new jobs may be waiting.
    work: bool,
    active: Option<ActiveJob>,
    paused: Option<String>,
    /// Watched sources by folder, for change notifications.
    watched: Vec<(PathBuf, i64)>,
    schedule: Option<Schedule>,
}

/// Runs the pipeline on two background threads: a scanner and a worker.
pub struct ImportPipeline {
    deps: PipelineDeps,
    shared: Mutex<Shared>,
    signal: Condvar,
    scanning: AtomicBool,
    started: AtomicBool,
    /// Set by [`ImportPipeline::stop`]: the background threads exit.
    stopped: AtomicBool,
    log_writes: AtomicUsize,
    last_progress: Mutex<Option<Instant>>,
    /// Sizes of catalogued media files: only files of these sizes can be
    /// duplicates and need hashing before they are copied.
    media_sizes: Mutex<Option<HashSet<u64>>>,
    /// Called after a photo was catalogued (thumbnails, analysis, series).
    on_imported: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    /// Called with a job once it ended as imported or duplicate: deletes
    /// the original where its folder does that (ADR-0017).
    after_import: Mutex<Option<AfterImportHook>>,
    /// Folders whose kept originals were reported in the log already, so
    /// a locked card does not fill it with one line per photo.
    reported_kept: Mutex<HashSet<i64>>,
    /// Set once started, for the watcher's callback.
    me: OnceLock<Weak<Self>>,
}

impl fmt::Debug for ImportPipeline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImportPipeline").finish_non_exhaustive()
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn modified_ns(fs: &dyn FileSystem, path: &Path) -> Option<i64> {
    fs.stamp(path)
        .ok()?
        .modified
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_nanos()).ok())
}

/// Free space a photo needs on the library disk before it is copied.
fn space_needed(job: &Job) -> u64 {
    job.files.iter().map(|f| f.size).sum::<u64>() + SPACE_RESERVE
}

fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes / 1_000_000)
}

/// RAW if present, else the image, else the first file (none for a job
/// whose files are gone).
fn primary(files: &[JobFile]) -> Option<&JobFile> {
    files
        .iter()
        .find(|f| f.format == MediaFormat::Raw)
        .or_else(|| files.iter().find(|f| f.format.role() != AssetRole::Sidecar))
        .or_else(|| files.first())
}

/// The path that names a job: its primary file's.
fn job_path(files: &[JobFile]) -> &Path {
    primary(files).map_or(Path::new(""), |f| f.path.as_path())
}

fn stem_key(name: &str) -> String {
    base_name(name)
        .unwrap_or_else(|| name.rsplit_once('.').map_or(name, |(s, _)| s))
        .to_lowercase()
}

impl ImportPipeline {
    pub fn new(deps: PipelineDeps) -> Self {
        Self {
            deps,
            shared: Mutex::new(Shared::default()),
            signal: Condvar::new(),
            scanning: AtomicBool::new(false),
            started: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            log_writes: AtomicUsize::new(0),
            last_progress: Mutex::new(None),
            media_sizes: Mutex::new(None),
            on_imported: Mutex::new(None),
            after_import: Mutex::new(None),
            reported_kept: Mutex::new(HashSet::new()),
            me: OnceLock::new(),
        }
    }

    /// Sets what runs after each catalogued photo.
    pub fn on_imported(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.on_imported.lock().expect("hook lock") = Some(Box::new(f));
    }

    /// Sets what deletes the original of a photo that was just imported.
    pub fn after_import(&self, f: impl Fn(i64) -> AfterImport + Send + Sync + 'static) {
        *self.after_import.lock().expect("hook lock") = Some(Arc::new(f));
    }

    fn log(&self, level: LogLevel, job_id: Option<i64>, photo_id: Option<PhotoId>, message: &str) {
        let _ = self.deps.store.append_log(level, job_id, photo_id, message);
        if self.log_writes.fetch_add(1, Ordering::Relaxed) % 500 == 499 {
            let _ = self.deps.store.prune_log(LOG_KEEP);
        }
    }

    // ---- sources ----

    /// The folder being culled in place, if any (ADR-0013): photos are
    /// catalogued where they are instead of being copied into a library.
    fn in_place(&self) -> Option<PathBuf> {
        self.deps
            .settings
            .load_settings()
            .ok()
            .and_then(|s| s.open_folder)
    }

    // ---- status and history ----

    fn wake_worker(&self) {
        self.shared.lock().expect("pipeline lock").work = true;
        self.signal.notify_all();
    }

    // ---- background threads ----

    /// Stops watching folders, and the scanner and worker after their
    /// current step; an interrupted photo resumes next time.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        self.deps.watcher.watch(&[], Arc::new(|_: &Path| {}));
        let _guard = self.shared.lock().expect("pipeline lock");
        self.signal.notify_all();
    }

    /// Resumes unfinished jobs, scans watched sources, and starts the
    /// scanner and worker threads (once).
    pub fn start(self: &Arc<Self>) {
        if self.started.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.me.set(Arc::downgrade(self));
        self.resume();
        self.sync_watches();
        self.scan_watched();
        self.wake_worker();
        let scanner = Arc::clone(self);
        std::thread::spawn(move || scanner.scanner());
        let worker = Arc::clone(self);
        std::thread::spawn(move || worker.worker());
    }

    /// Puts photos interrupted by a stop back in the queue.
    pub fn resume(&self) {
        if let Ok(n) = self.deps.store.requeue_unfinished()
            && n > 0
        {
            self.log(
                LogLevel::Info,
                None,
                None,
                &format!("Resuming {n} photos interrupted when the app stopped"),
            );
        }
    }

    fn worker(&self) {
        loop {
            if self.stopped.load(Ordering::Acquire) {
                return;
            }
            if !self.run_next() {
                let mut shared = self.shared.lock().expect("pipeline lock");
                let wait = if shared.paused.is_some() {
                    PAUSE_RETRY
                } else {
                    Duration::from_secs(60)
                };
                if !shared.work && !self.stopped.load(Ordering::Acquire) {
                    shared = self
                        .signal
                        .wait_timeout(shared, wait)
                        .expect("pipeline lock")
                        .0;
                }
                shared.work = false;
            }
        }
    }

    /// Imports every queued photo on the calling thread (tests and tools);
    /// returns how many jobs were processed.
    pub fn run_until_idle(&self) -> usize {
        let mut n = 0;
        while self.run_next() {
            n += 1;
        }
        n
    }

    /// Processes the next queued job; `false` when there is nothing to do
    /// (or importing is paused).
    fn run_next(&self) -> bool {
        let job = match self.deps.store.next_job() {
            Ok(Some(job)) => job,
            Ok(None) => {
                // Nothing waits, so nothing is paused.
                if self
                    .shared
                    .lock()
                    .expect("pipeline lock")
                    .paused
                    .take()
                    .is_some()
                {
                    self.emit_progress(true);
                }
                return false;
            }
            Err(e) => {
                self.log(
                    LogLevel::Error,
                    None,
                    None,
                    &format!("Cannot read the import queue: {e}"),
                );
                return false;
            }
        };
        let root = match self.usable_library() {
            Ok(root) => root,
            Err(reason) => {
                self.pause(&reason, None);
                return false;
            }
        };
        let needed = space_needed(&job);
        if self.in_place().is_none()
            && let Ok(free) = self.deps.fs.available_space(&root)
            && free < needed
        {
            self.pause(
                LIBRARY_FULL,
                Some(format!(
                    "{} free in {}, {} needs {}",
                    megabytes(free),
                    root.display(),
                    file_name(job_path(&job.files)),
                    megabytes(needed)
                )),
            );
            return false;
        }
        let was_paused = self.shared.lock().expect("pipeline lock").paused.take();
        if was_paused.is_some() {
            // Photos left in progress when a disk filled up.
            let _ = self.deps.store.requeue_unfinished();
            self.log(LogLevel::Info, None, None, "Importing resumed");
            self.emit_progress(true);
        }
        if let Some(reason) = self.process(&root, &job) {
            // Not the photo's fault: it waits for space instead of failing.
            self.set_stage(&job, JobStage::Queued, None, None);
            self.pause(reason, None);
            return false;
        }
        self.delete_original(&job);
        true
    }

    /// Stops taking photos until the cause is gone; logs a new cause once.
    fn pause(&self, reason: &str, detail: Option<String>) {
        let mut shared = self.shared.lock().expect("pipeline lock");
        if shared.paused.as_deref() == Some(reason) {
            return;
        }
        shared.paused = Some(reason.to_owned());
        drop(shared);
        let message = match detail {
            Some(detail) => format!("Importing paused: {reason} ({detail})"),
            None => format!("Importing paused: {reason}"),
        };
        self.log(LogLevel::Warn, None, None, &message);
        self.emit_progress(true);
    }

    fn usable_library(&self) -> Result<PathBuf, String> {
        let settings = self
            .deps
            .settings
            .load_settings()
            .map_err(|e| e.to_string())?;
        let root = settings
            .library_root
            .ok_or("choose a library folder in Settings")?;
        if settings.open_folder.is_some() {
            // Nothing is written there but sidecars, which may fail alone.
            self.deps.fs.list_dir(&root).map_err(|reason| {
                format!("the folder {} is not available ({reason})", root.display())
            })?;
            return Ok(root);
        }
        self.deps.fs.probe_writable_dir(&root).map_err(|reason| {
            format!(
                "the library folder {} is not available ({reason})",
                root.display()
            )
        })?;
        Ok(root)
    }

    fn set_stage(&self, job: &Job, stage: JobStage, photo: Option<PhotoId>, error: Option<&str>) {
        let _ = self.deps.store.set_job_stage(job.id, stage, photo, error);
        let mut shared = self.shared.lock().expect("pipeline lock");
        shared.active = (!stage.is_final()).then(|| ActiveJob {
            job_id: job.id,
            file_name: file_name(job_path(&job.files)),
            stage,
        });
        drop(shared);
        self.emit_progress(stage.is_final() && stage != JobStage::Imported);
    }
}

mod originals;
mod process;
mod scanning;
mod sources;
mod status;
#[cfg(test)]
mod tests;
mod types;
pub use types::*;
