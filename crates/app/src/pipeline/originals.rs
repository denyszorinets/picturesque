//! Deleting a source's originals right after import (ADR-0017).

use super::*;

impl ImportPipeline {
    /// Deletes the originals of photos imported before their folder was
    /// switched to deleting right after each import. Returns how many
    /// photos were looked at; folders that do not delete right away skip
    /// each one without touching the disk.
    pub fn delete_leftover_originals(&self) -> usize {
        let Ok(sources) = self.deps.store.sources() else {
            return 0;
        };
        let mut seen = 0;
        for source in sources {
            let Ok(jobs) = self.deps.store.cleanup_candidates(source.id, None) else {
                continue;
            };
            for job in jobs {
                seen += 1;
                self.delete_original(&job);
            }
        }
        seen
    }

    /// Frees the space of an original whose copy was just verified, in
    /// folders that delete right after each import.
    pub(super) fn delete_original(&self, job: &Job) {
        // Cloned out: the hook reads files and must not hold the lock.
        let hook = self.after_import.lock().expect("hook lock").clone();
        let Some(hook) = hook else { return };
        let outcome = hook(job.id);
        let Some(source_id) = job.source_id else {
            return;
        };
        let reason = match outcome {
            AfterImport::Kept(reason) => reason,
            AfterImport::Deleted => {
                // Working again: a new problem is worth a new line.
                self.reported_kept
                    .lock()
                    .expect("kept lock")
                    .remove(&source_id);
                return;
            }
            AfterImport::Skipped => return,
        };
        if self
            .reported_kept
            .lock()
            .expect("kept lock")
            .insert(source_id)
        {
            self.log(
                LogLevel::Warn,
                Some(job.id),
                None,
                &format!(
                    "{}: original kept, {reason}. Later originals that cannot be deleted are not listed.",
                    file_name(job_path(&job.files))
                ),
            );
        }
    }
}
