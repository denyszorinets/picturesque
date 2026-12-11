//! What the pipeline reports: status, jobs and the log, and retrying failed jobs.

use super::*;

impl ImportPipeline {
    pub fn status(&self) -> PipelineStatus {
        let counts: HashMap<JobStage, usize> = self
            .deps
            .store
            .job_counts()
            .unwrap_or_default()
            .into_iter()
            .collect();
        let count = |s: JobStage| counts.get(&s).copied().unwrap_or(0);
        let shared = self.shared.lock().expect("pipeline lock");
        PipelineStatus {
            queued: count(JobStage::Queued) + count(JobStage::Reading) + count(JobStage::Copying),
            imported: count(JobStage::Imported),
            duplicates: count(JobStage::Duplicate),
            failed: count(JobStage::Failed),
            active: shared.active.clone(),
            scanning: self.scanning.load(Ordering::Acquire),
            paused: shared.paused.clone(),
        }
    }

    /// Jobs newest first; `details` adds thumbnail and analysis state for
    /// imported photos.
    pub fn jobs(
        &self,
        filter: JobFilter,
        limit: usize,
        before: Option<i64>,
        details: &dyn Fn(PhotoId) -> (bool, [usize; 2]),
    ) -> Result<Vec<JobView>, PipelineError> {
        let stages = filter.stages();
        let jobs = self
            .deps
            .store
            .jobs(stages.as_deref(), limit.clamp(1, 500), before)?;
        Ok(jobs
            .into_iter()
            .map(|job| {
                let first = job_path(&job.files);
                let (thumbnail, analysis) = match (job.stage, job.photo_id) {
                    (JobStage::Imported, Some(id)) => {
                        let (t, a) = details(id);
                        (Some(t), Some(a))
                    }
                    _ => (None, None),
                };
                JobView {
                    id: job.id,
                    file_name: file_name(first),
                    source_path: first.display().to_string(),
                    files: job.files.iter().map(|f| file_name(&f.path)).collect(),
                    stage: job.stage,
                    error: job.error.clone(),
                    photo_id: job.photo_id.map(|p| p.0),
                    updated_at: job.updated_at.clone(),
                    failed_stage: job.failed_stage,
                    thumbnail,
                    analysis,
                }
            })
            .collect())
    }

    pub fn log_entries(
        &self,
        min_level: LogLevel,
        limit: usize,
        before: Option<i64>,
    ) -> Result<Vec<LogEntry>, PipelineError> {
        Ok(self
            .deps
            .store
            .log(min_level, limit.clamp(1, 1000), before)?)
    }

    /// Forgets the deleted rejects (ADR-0018) and queues again the photos
    /// that were skipped because of them; returns how many were remembered.
    pub fn forget_deleted_rejects(&self) -> Result<usize, PipelineError> {
        let forgotten = self.deps.catalog.forget_deleted_media()?;
        *self.media_sizes.lock().expect("sizes lock") = None;
        let n = self.deps.store.requeue_deleted_duplicates()?;
        if n > 0 {
            self.log(
                LogLevel::Info,
                None,
                None,
                &format!("Importing {n} photos again that were deleted as rejects"),
            );
            self.wake_worker();
        }
        self.emit_progress(true);
        Ok(forgotten)
    }

    pub fn retry(&self, ids: Option<&[i64]>) -> Result<usize, PipelineError> {
        let n = self.deps.store.retry_failed(ids)?;
        if n > 0 {
            self.log(
                LogLevel::Info,
                None,
                None,
                &format!("Retrying {n} failed photos"),
            );
            self.wake_worker();
        }
        self.emit_progress(true);
        Ok(n)
    }

    pub(super) fn emit_progress(&self, force: bool) {
        let mut last = self.last_progress.lock().expect("progress lock");
        if !force && last.is_some_and(|t| t.elapsed() < PROGRESS_INTERVAL) {
            return;
        }
        *last = Some(Instant::now());
        drop(last);
        self.deps
            .events
            .emit(&AppEvent::PipelineProgress(self.status()));
    }
}
