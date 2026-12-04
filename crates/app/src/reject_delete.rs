//! Deleting rejected photos for good, to free space (ADR-0018).
//!
//! Every photo flagged reject, in place or already in `_Rejected`, loses all
//! its files and its catalog entry. Only the content hash of its media files
//! stays (`deleted_media`), so the same file is skipped when imported again.
//!
//! A run is confirmed against a plan, works in the background one photo at a
//! time and can be cancelled between photos. Each photo is checked right
//! before it is deleted: it must still be a reject, its paths must stay
//! inside the library and its media files must still be what the catalog
//! recorded (size and hash). Otherwise the whole photo stays and is
//! reported. Media files go first, then sidecars; the catalog entry goes
//! last, together with the hashes, so a crash in between leaves a photo
//! whose files are gone and that the next run finishes.

use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use picturesque_core::decision::Flag;
use picturesque_core::photo::{Asset, Photo, PhotoId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ports::catalog::{CatalogError, DeletedMedia, PhotoCatalog};
use crate::ports::events::{AppEvent, EventSink};
use crate::ports::fs::FileSystem;
use crate::ports::settings::SettingsStore;
use crate::rejects::in_rejected;
use crate::series::SeriesService;
use crate::thumbnails::ThumbnailService;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// What `plan_delete_rejects` reports before deleting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RejectDeletePlan {
    pub photos: usize,
    pub files: usize,
    #[ts(type = "number")]
    pub bytes: u64,
    /// Of those photos, how many are in `_Rejected` already.
    pub in_rejected: usize,
    /// Files the catalog lists that are not on disk any more.
    pub missing_files: usize,
    /// Deleted media files remembered so far.
    pub remembered: usize,
}

/// Arguments of `delete_rejects`: the plan the user confirmed.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DeleteRejectsArgs {
    pub expected_photos: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RejectDeleteState {
    Idle,
    Running,
    Completed,
    Cancelled,
}

/// A photo that was not deleted, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RejectDeleteKept {
    #[ts(type = "number")]
    pub photo_id: i64,
    pub reason: String,
}

/// Returned by `delete_rejects` and `delete_rejects_status`, and sent as
/// `reject_delete_progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RejectDeleteStatus {
    pub state: RejectDeleteState,
    /// Photos looked at so far, deleted or kept.
    pub done: usize,
    pub total: usize,
    pub deleted: usize,
    /// Photos whose files were gone already (deleted by hand).
    pub gone: usize,
    pub files: usize,
    #[ts(type = "number")]
    pub bytes: u64,
    pub kept: Vec<RejectDeleteKept>,
}

impl RejectDeleteStatus {
    fn idle() -> Self {
        Self {
            state: RejectDeleteState::Idle,
            done: 0,
            total: 0,
            deleted: 0,
            gone: 0,
            files: 0,
            bytes: 0,
            kept: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RejectDeleteError {
    /// Deleting is not possible now; the message says why.
    Invalid(String),
    /// A run is going already.
    Busy,
    Catalog(CatalogError),
}

impl fmt::Display for RejectDeleteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(m) => f.write_str(m),
            Self::Busy => f.write_str("Rejects are being deleted already."),
            Self::Catalog(e) => e.fmt(f),
        }
    }
}

impl From<CatalogError> for RejectDeleteError {
    fn from(e: CatalogError) -> Self {
        Self::Catalog(e)
    }
}

/// What happened to one photo.
enum Outcome {
    Deleted {
        files: usize,
        bytes: u64,
    },
    /// Every file was gone already.
    Gone,
}

/// Deletes rejects, one run at a time in the background.
pub struct RejectDeleteService {
    catalog: Arc<dyn PhotoCatalog>,
    fs: Arc<dyn FileSystem>,
    settings: Arc<dyn SettingsStore>,
    events: Arc<dyn EventSink>,
    thumbnails: Arc<ThumbnailService>,
    series: Arc<SeriesService>,
    /// Shared with `RejectsService`: no move while deleting.
    exclusive: Arc<Mutex<()>>,
    status: Mutex<RejectDeleteStatus>,
    cancel: AtomicBool,
}

impl fmt::Debug for RejectDeleteService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RejectDeleteService")
            .finish_non_exhaustive()
    }
}

/// A path that stays inside the library root.
fn inside(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn media(photo: &Photo) -> Vec<&Asset> {
    photo
        .assets
        .raw()
        .into_iter()
        .chain(photo.assets.image())
        .collect()
}

fn files(photo: &Photo) -> Vec<&Asset> {
    let mut all = media(photo);
    all.extend(photo.assets.sidecars());
    all
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl RejectDeleteService {
    pub fn new(
        catalog: Arc<dyn PhotoCatalog>,
        fs: Arc<dyn FileSystem>,
        settings: Arc<dyn SettingsStore>,
        events: Arc<dyn EventSink>,
        thumbnails: Arc<ThumbnailService>,
        series: Arc<SeriesService>,
        exclusive: Arc<Mutex<()>>,
    ) -> Self {
        Self {
            catalog,
            fs,
            settings,
            events,
            thumbnails,
            series,
            exclusive,
            status: Mutex::new(RejectDeleteStatus::idle()),
            cancel: AtomicBool::new(false),
        }
    }

    pub fn status(&self) -> RejectDeleteStatus {
        self.status.lock().expect("reject delete lock").clone()
    }

    pub fn cancel(&self) -> RejectDeleteStatus {
        self.cancel.store(true, Ordering::Release);
        self.status()
    }

    /// The library folder, if deleting is possible at all.
    fn root(&self) -> Result<PathBuf, RejectDeleteError> {
        let settings = self.settings.load_settings()?;
        if settings.open_folder.is_some() {
            return Err(RejectDeleteError::Invalid(
                "In a folder culled in place, clear the folder instead; the library's rejects \
                 are not touched there."
                    .into(),
            ));
        }
        let root = settings
            .library_root
            .ok_or_else(|| RejectDeleteError::Invalid("Choose a library folder first.".into()))?;
        // An unmounted disk must not look like "everything is gone".
        if self.fs.list_dir(&root).is_err() {
            return Err(RejectDeleteError::Invalid(format!(
                "The library folder {} cannot be read; nothing is deleted.",
                root.display()
            )));
        }
        Ok(root)
    }

    /// Every rejected photo.
    fn rejected(&self) -> Result<Vec<Photo>, RejectDeleteError> {
        let mut photos = Vec::new();
        for id in self.catalog.rejected_photos()? {
            if let Some(photo) = self.catalog.photo(id)? {
                photos.push(photo);
            }
        }
        Ok(photos)
    }

    pub fn plan(&self) -> Result<RejectDeletePlan, RejectDeleteError> {
        let root = self.root()?;
        let photos = self.rejected()?;
        let mut plan = RejectDeletePlan {
            photos: photos.len(),
            files: 0,
            bytes: 0,
            in_rejected: 0,
            missing_files: 0,
            remembered: self.catalog.deleted_media_count()?,
        };
        for photo in &photos {
            let all = files(photo);
            plan.files += all.len();
            plan.bytes += all.iter().map(|a| a.size).sum::<u64>();
            plan.in_rejected += usize::from(all.iter().all(|a| in_rejected(&a.path)));
            plan.missing_files += all
                .iter()
                .filter(|a| !self.fs.exists(&root.join(&a.path)))
                .count();
        }
        Ok(plan)
    }

    /// Starts deleting in the background what the confirmed plan said.
    pub fn start(
        self: &Arc<Self>,
        args: DeleteRejectsArgs,
    ) -> Result<RejectDeleteStatus, RejectDeleteError> {
        let (root, ids) = self.begin(args)?;
        let service = Arc::clone(self);
        std::thread::spawn(move || service.run(&root, &ids));
        Ok(self.status())
    }

    /// Deletes on the calling thread (tests and tools).
    pub fn run_now(
        self: &Arc<Self>,
        args: DeleteRejectsArgs,
    ) -> Result<RejectDeleteStatus, RejectDeleteError> {
        let (root, ids) = self.begin(args)?;
        self.run(&root, &ids);
        Ok(self.status())
    }

    fn begin(&self, args: DeleteRejectsArgs) -> Result<(PathBuf, Vec<PhotoId>), RejectDeleteError> {
        let plan = self.plan()?;
        // Only the count: sidecar writes change the bytes meanwhile, and each
        // photo is checked again before it is deleted.
        if plan.photos != args.expected_photos {
            return Err(RejectDeleteError::Invalid(
                "The rejects changed since you looked; review them again.".into(),
            ));
        }
        let root = self.root()?;
        let ids = self.catalog.rejected_photos()?;
        let mut status = self.status.lock().expect("reject delete lock");
        if status.state == RejectDeleteState::Running || self.exclusive.try_lock().is_err() {
            return Err(RejectDeleteError::Busy);
        }
        *status = RejectDeleteStatus {
            state: RejectDeleteState::Running,
            total: ids.len(),
            ..RejectDeleteStatus::idle()
        };
        self.cancel.store(false, Ordering::Release);
        Ok((root, ids))
    }

    fn run(&self, root: &Path, ids: &[PhotoId]) {
        let _exclusive = self.exclusive.lock().expect("rejects lock");
        let mut last_sent = Instant::now();
        for id in ids {
            if self.cancel.load(Ordering::Acquire) {
                self.status.lock().expect("reject delete lock").state =
                    RejectDeleteState::Cancelled;
                break;
            }
            let outcome = self.remove(root, *id);
            {
                let mut status = self.status.lock().expect("reject delete lock");
                status.done += 1;
                match outcome {
                    Ok(Outcome::Deleted { files, bytes }) => {
                        status.deleted += 1;
                        status.files += files;
                        status.bytes += bytes;
                    }
                    Ok(Outcome::Gone) => status.gone += 1,
                    Err(reason) => status.kept.push(RejectDeleteKept {
                        photo_id: id.0,
                        reason,
                    }),
                }
            }
            if last_sent.elapsed() >= PROGRESS_INTERVAL {
                last_sent = Instant::now();
                self.events
                    .emit(&AppEvent::RejectDeleteProgress(self.status()));
            }
        }
        {
            let mut status = self.status.lock().expect("reject delete lock");
            if status.state == RejectDeleteState::Running {
                status.state = RejectDeleteState::Completed;
            }
        }
        // Series and best photos lose members.
        self.series.notify();
        self.events
            .emit(&AppEvent::RejectDeleteProgress(self.status()));
    }

    /// Checks one photo and deletes it, or says why it stays.
    fn remove(&self, root: &Path, id: PhotoId) -> Result<Outcome, String> {
        let text = |e: CatalogError| e.to_string();
        let Some(photo) = self.catalog.photo(id).map_err(text)? else {
            return Ok(Outcome::Gone);
        };
        if self.catalog.decision(id).map_err(text)?.flag != Flag::Reject {
            return Err("it is not a reject any more".into());
        }
        let all = files(&photo);
        if let Some(bad) = all.iter().find(|a| !inside(&a.path)) {
            return Err(format!("{} is outside the library", bad.path.display()));
        }
        // Media files must still be what was imported.
        let mut present = Vec::new();
        for asset in media(&photo) {
            let path = root.join(&asset.path);
            if !self.fs.exists(&path) {
                continue;
            }
            match self.fs.hash_file(&path) {
                Ok((hash, size)) if hash == asset.hash && size == asset.size => {
                    present.push(asset);
                }
                Ok(_) => {
                    return Err(format!(
                        "{} changed since it was imported",
                        asset.path.display()
                    ));
                }
                Err(e) => return Err(format!("cannot read {}: {e}", asset.path.display())),
            }
        }
        // Media files first: a photo is gone once they are.
        let (mut files_deleted, mut bytes) = (0, 0);
        let sidecars = photo.assets.sidecars();
        for asset in present.iter().copied().chain(sidecars) {
            let path = root.join(&asset.path);
            if !self.fs.exists(&path) {
                continue;
            }
            if let Err(e) = self.fs.remove_file(&path) {
                let reason = format!("cannot delete {}: {e}", asset.path.display());
                return Err(if files_deleted > 0 {
                    format!("{reason}; {files_deleted} of its files were deleted already")
                } else {
                    reason
                });
            }
            files_deleted += 1;
            bytes += asset.size;
        }
        let remembered: Vec<DeletedMedia> = media(&photo)
            .into_iter()
            .map(|a| DeletedMedia {
                hash: a.hash,
                size: a.size,
                name: file_name(&a.path),
            })
            .collect();
        self.catalog
            .delete_photo_remembering(id, &remembered)
            .map_err(|e| {
                format!("its files were deleted but the catalog could not be updated: {e}")
            })?;
        for m in &remembered {
            self.thumbnails.evict(&m.hash);
        }
        Ok(if files_deleted == 0 {
            Outcome::Gone
        } else {
            Outcome::Deleted {
                files: files_deleted,
                bytes,
            }
        })
    }
}

#[cfg(test)]
mod tests;
