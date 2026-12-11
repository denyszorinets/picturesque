//! Scanning sources for photos: on request, on a schedule, and when a watched folder changes.

use super::*;

impl ImportPipeline {
    /// Asks for a scan of every watched source.
    pub fn scan_watched(&self) {
        for source in self.deps.store.sources().unwrap_or_default() {
            if source.watch {
                self.request_scan(Some(source.id));
            }
        }
    }

    /// Watches the watched sources' folders (once started).
    pub(super) fn sync_watches(&self) {
        let Some(me) = self.me.get().cloned() else {
            return;
        };
        let watched: Vec<(PathBuf, i64)> = self
            .deps
            .store
            .sources()
            .unwrap_or_default()
            .into_iter()
            .filter(|s| s.watch)
            .map(|s| (s.path, s.id))
            .collect();
        let folders: Vec<PathBuf> = watched.iter().map(|(p, _)| p.clone()).collect();
        self.shared.lock().expect("pipeline lock").watched = watched;
        let failed = self.deps.watcher.watch(
            &folders,
            Arc::new(move |folder: &Path| {
                if let Some(pipeline) = me.upgrade() {
                    pipeline.folder_changed(folder);
                }
            }),
        );
        for (folder, reason) in failed {
            self.log(
                LogLevel::Warn,
                None,
                None,
                &format!(
                    "Cannot watch {} for new photos ({reason}); it is still scanned periodically",
                    folder.display()
                ),
            );
        }
    }

    /// Something changed in a watched folder: scan it once it is quiet.
    pub fn folder_changed(&self, folder: &Path) {
        let mut shared = self.shared.lock().expect("pipeline lock");
        let Some(id) = shared
            .watched
            .iter()
            .find(|(p, _)| p == folder)
            .map(|&(_, id)| id)
        else {
            return;
        };
        let now = Instant::now();
        shared
            .schedule
            .get_or_insert_with(|| Schedule::new(now))
            .changed(id, now);
        self.signal.notify_all();
    }

    /// The periodic rescan interval, if any.
    pub(super) fn rescan_interval(&self) -> Option<Duration> {
        let minutes = self
            .deps
            .settings
            .load_settings()
            .map(|s| s.import.rescan_minutes)
            .unwrap_or(5);
        (minutes > 0).then(|| Duration::from_secs(60 * u64::from(minutes)))
    }

    pub(super) fn scanner(&self) {
        // Settings changes take effect within this long.
        const MAX_WAIT: Duration = Duration::from_secs(60);
        loop {
            if self.stopped.load(Ordering::Acquire) {
                return;
            }
            let rescan = self.rescan_interval();
            let requests = {
                let mut shared = self.shared.lock().expect("pipeline lock");
                loop {
                    let now = Instant::now();
                    let due = shared
                        .schedule
                        .get_or_insert_with(|| Schedule::new(now))
                        .due(now, rescan);
                    let mut requests = std::mem::take(&mut shared.scan_requests);
                    requests.extend(due.changed.into_iter().map(Some));
                    if due.rescan {
                        requests.extend(shared.watched.iter().map(|&(_, id)| Some(id)));
                    }
                    if !requests.is_empty() || self.stopped.load(Ordering::Acquire) {
                        break requests;
                    }
                    let wait = due.wait.unwrap_or(MAX_WAIT).min(MAX_WAIT);
                    let (guard, timeout) = self
                        .signal
                        .wait_timeout(shared, wait)
                        .expect("pipeline lock");
                    shared = guard;
                    if timeout.timed_out() && due.wait.is_none_or(|w| w >= MAX_WAIT) {
                        // Pick up a changed rescan interval.
                        break HashSet::new();
                    }
                }
            };
            self.scan_now(&requests);
        }
    }

    /// Scans the requested sources (`None` = all) on the calling thread.
    pub fn scan_now(&self, requests: &HashSet<Option<i64>>) {
        let sources: Vec<ImportSource> = self
            .deps
            .store
            .sources()
            .unwrap_or_default()
            .into_iter()
            .filter(|s| requests.contains(&None) || requests.contains(&Some(s.id)))
            .collect();
        if sources.is_empty() {
            return;
        }
        self.scanning.store(true, Ordering::Release);
        self.emit_progress(true);
        for source in sources {
            self.scan_source(&source);
        }
        self.scanning.store(false, Ordering::Release);
        self.emit_progress(true);
    }

    pub(super) fn scan_source(&self, source: &ImportSource) {
        let fs = self.deps.fs.as_ref();
        if let Err(reason) = fs.list_dir(&source.path) {
            let message = format!(
                "Cannot read import folder {}: {reason}",
                source.path.display()
            );
            if source.scan_error.as_deref() != Some(message.as_str()) {
                self.log(LogLevel::Error, None, None, &message);
            }
            let _ = self.deps.store.record_scan(source.id, Some(&message));
            return;
        }
        let in_place = self.in_place().is_some();
        // In place, the folder is the library; sidecars are found when a
        // photo is read, so writing one does not import the photo again.
        let skip: Vec<PathBuf> = if in_place {
            Vec::new()
        } else {
            self.deps
                .settings
                .load_settings()
                .ok()
                .and_then(|s| s.library_root)
                .into_iter()
                .collect()
        };
        let report = scan_sources(fs, std::slice::from_ref(&source.path), &skip);
        for (path, reason) in &report.unreadable {
            self.log(
                LogLevel::Warn,
                None,
                None,
                &format!("Cannot read folder {}: {reason}", path.display()),
            );
        }
        let mut queued = 0;
        for photo in &report.photos {
            let files: Vec<JobFile> = photo
                .files()
                .filter(|f| !(in_place && f.format.role() == AssetRole::Sidecar))
                .map(|f| JobFile {
                    path: f.path.clone(),
                    format: f.format,
                    size: f.size,
                    modified_ns: modified_ns(fs, &f.path),
                })
                .collect();
            let key = photo.primary().path.clone();
            match self.deps.store.offer_job(source.id, &key, &files) {
                Ok(Some(_)) => {
                    queued += 1;
                    if queued % 50 == 1 {
                        self.wake_worker();
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    self.log(
                        LogLevel::Error,
                        None,
                        None,
                        &format!("Cannot queue {}: {e}", key.display()),
                    );
                }
            }
        }
        if queued > 0 {
            self.log(
                LogLevel::Info,
                None,
                None,
                &format!("Found {queued} new photos in {}", source.path.display()),
            );
            self.wake_worker();
        }
        let _ = self.deps.store.record_scan(source.id, None);
    }
}
