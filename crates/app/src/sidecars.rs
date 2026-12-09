//! Keeping XMP sidecars in step with decisions (ADR-0009).
//!
//! Changing a decision marks it dirty in the catalog. A background worker
//! writes dirty decisions to sidecars shortly after changes stop (so rapid
//! culling writes each file once), and at startup.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use picturesque_core::grouping::base_name;
use picturesque_core::photo::Photo;
use serde::Serialize;
use ts_rs::TS;

use picturesque_core::decision::Flag;

use crate::ports::catalog::{DirtyDecision, PhotoCatalog};
use crate::ports::events::{AppEvent, EventSink};
use crate::ports::settings::SettingsStore;
use crate::ports::sidecars::{ColorLabel, SidecarStore, SidecarValues};
use crate::settings::{Settings, SidecarNaming};

/// How long to wait after the last change before writing.
pub const DEBOUNCE: Duration = Duration::from_millis(750);

/// Outcome of writing dirty decisions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlushReport {
    pub written: usize,
    /// Photos whose sidecar could not be written, with the reason.
    pub failed: Vec<(i64, String)>,
}

/// Whether decisions have reached their sidecars (`sidecar_status`, and
/// `sidecar_progress` events).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SidecarStatus {
    /// Photos whose sidecar does not yet hold their latest decision.
    pub pending: usize,
    /// Photos whose sidecar could not be written by the latest attempt.
    pub failed: usize,
    /// Why the first of those failed.
    pub error: Option<String>,
    /// The folder the sidecars are written in (the library), if set.
    pub folder: Option<String>,
}

pub struct SidecarService {
    catalog: Arc<dyn PhotoCatalog>,
    settings: Arc<dyn SettingsStore>,
    store: Arc<dyn SidecarStore>,
    events: Arc<dyn EventSink>,
    notify: Mutex<Option<Sender<()>>>,
    /// Failures of the latest flush.
    failed: Mutex<Vec<(i64, String)>>,
}

impl std::fmt::Debug for SidecarService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidecarService").finish_non_exhaustive()
    }
}

/// The sidecar to write for a photo: its existing sidecar, or a new one
/// named after its primary (RAW) file.
pub fn sidecar_path(photo: &Photo, naming: SidecarNaming) -> PathBuf {
    if let Some(existing) = photo.assets.sidecars().iter().find(|s| s.format.is_xmp()) {
        return existing.path.clone();
    }
    let primary = &photo.assets.primary().path;
    let name = primary
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = match naming {
        SidecarNaming::FileExtension => format!("{name}.xmp"),
        SidecarNaming::BaseName => format!("{}.xmp", base_name(&name).unwrap_or(&name)),
    };
    primary.with_file_name(file)
}

/// Every sidecar a photo's decision is written to. In the library, one
/// ([`sidecar_path`]). In a folder culled in place (`every_file`), also
/// one per RAW and image file, since darktable imports each file of a
/// RAW+JPEG pair as its own image with its own sidecar; sidecars that
/// already exist are kept up to date as well.
pub fn sidecar_paths(photo: &Photo, naming: SidecarNaming, every_file: bool) -> Vec<PathBuf> {
    if !every_file {
        return vec![sidecar_path(photo, naming)];
    }
    let mut paths: Vec<PathBuf> = photo
        .assets
        .sidecars()
        .iter()
        .filter(|s| s.format.is_xmp())
        .map(|s| s.path.clone())
        .collect();
    let media = [photo.assets.primary(), photo.assets.display()];
    for file in media {
        let name = file
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let own = format!("{name}.xmp");
        let has_own = paths.iter().any(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&own))
        });
        if has_own {
            continue;
        }
        let new = match naming {
            SidecarNaming::FileExtension => file.path.with_file_name(own),
            SidecarNaming::BaseName => file
                .path
                .with_file_name(format!("{}.xmp", base_name(&name).unwrap_or(&name))),
        };
        if !paths.contains(&new) {
            paths.push(new);
        }
    }
    paths
}

/// The colour label a photo gets in its sidecars: the pick label for
/// picks, the auto-pick label for unflagged photos marked when a folder
/// was finished (`docs/reference/settings.rst`).
fn label_for(item: &DirtyDecision, settings: &Settings) -> Option<ColorLabel> {
    match item.decision.flag {
        Flag::Pick => settings.labels.pick,
        Flag::Unflagged if item.auto_labeled => settings.labels.auto_pick,
        Flag::Unflagged | Flag::Reject => None,
    }
}

impl SidecarService {
    pub fn new(
        catalog: Arc<dyn PhotoCatalog>,
        settings: Arc<dyn SettingsStore>,
        store: Arc<dyn SidecarStore>,
        events: Arc<dyn EventSink>,
    ) -> Self {
        Self {
            catalog,
            settings,
            store,
            events,
            notify: Mutex::new(None),
            failed: Mutex::new(Vec::new()),
        }
    }

    /// How many decisions still wait for their sidecar, and what failed.
    pub fn status(&self) -> SidecarStatus {
        let pending = self.catalog.dirty_decisions().map_or(0, |d| d.len());
        let folder = self
            .settings
            .load_settings()
            .ok()
            .and_then(|s| s.library_root)
            .map(|root| root.to_string_lossy().into_owned());
        let failed = self.failed.lock().expect("failed lock");
        SidecarStatus {
            pending,
            failed: failed.len(),
            error: failed.first().map(|(_, reason)| reason.clone()),
            folder,
        }
    }

    fn report(&self) {
        self.events.emit(&AppEvent::SidecarProgress(self.status()));
    }

    /// Writes every dirty decision now.
    pub fn flush(&self) -> FlushReport {
        let report = self.write_dirty();
        *self.failed.lock().expect("failed lock") = report.failed.clone();
        self.report();
        report
    }

    fn write_dirty(&self) -> FlushReport {
        let mut report = FlushReport::default();
        let (Ok(dirty), Ok(settings)) = (
            self.catalog.dirty_decisions(),
            self.settings.load_settings(),
        ) else {
            return report;
        };
        let Some(root) = settings.library_root.clone() else {
            return report;
        };
        let every_file = settings.open_folder.is_some();
        for item in dirty {
            let values = SidecarValues {
                decision: item.decision,
                label: label_for(&item, &settings),
            };
            match self.write_one(&root, item.id, values, settings.sidecar_naming, every_file) {
                Ok(()) => {
                    let _ = self.catalog.mark_sidecar_written(item.id, &item.token);
                    report.written += 1;
                }
                Err(reason) => report.failed.push((item.id.0, reason)),
            }
        }
        report
    }

    fn write_one(
        &self,
        root: &Path,
        id: picturesque_core::photo::PhotoId,
        values: SidecarValues,
        naming: SidecarNaming,
        every_file: bool,
    ) -> Result<(), String> {
        let photo = self
            .catalog
            .photo(id)
            .map_err(|e| e.to_string())?
            .ok_or("photo no longer exists")?;
        for relative in sidecar_paths(&photo, naming, every_file) {
            let (hash, size) = self.store.write(&root.join(&relative), values)?;
            self.catalog
                .upsert_sidecar(id, &relative, size, &hash)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Reports the new pending count and asks the background worker to
    /// write soon. The worker only writes once
    /// [`SidecarService::start`] has been called.
    pub fn notify(&self) {
        self.report();
        if let Some(tx) = self.notify.lock().expect("notify lock").as_ref() {
            let _ = tx.send(());
        }
    }

    /// Writes what is pending, then stops the background worker.
    pub fn stop(&self) {
        self.flush();
        *self.notify.lock().expect("notify lock") = None;
    }

    /// Starts the background worker; it flushes once immediately (to catch
    /// up after a restart), then after each burst of changes.
    pub fn start(self: &Arc<Self>) {
        let (tx, rx) = channel();
        *self.notify.lock().expect("notify lock") = Some(tx);
        let service = Arc::clone(self);
        std::thread::spawn(move || {
            service.flush();
            worker(&service, &rx);
        });
    }
}

fn worker(service: &SidecarService, rx: &Receiver<()>) {
    while rx.recv().is_ok() {
        // Wait until changes have stopped for DEBOUNCE.
        loop {
            match rx.recv_timeout(DEBOUNCE) {
                Ok(()) => continue,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        service.flush();
    }
}

#[cfg(test)]
mod tests;
