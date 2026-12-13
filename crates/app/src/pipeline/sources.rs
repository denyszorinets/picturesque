//! Import sources: adding, removing and configuring folders.

use super::*;

impl ImportPipeline {
    pub fn sources(&self) -> Result<Vec<ImportSource>, PipelineError> {
        Ok(self.deps.store.sources()?)
    }

    /// Adds a folder to import from and scans it.
    pub fn add_source(&self, path: &Path, watch: bool) -> Result<ImportSource, PipelineError> {
        if !crate::ports::fs::is_absolute(path) {
            return Err(PipelineError::Invalid(format!(
                "The folder must be an absolute path, got `{}`.",
                path.display()
            )));
        }
        self.deps.fs.list_dir(path).map_err(|reason| {
            PipelineError::Invalid(format!("Cannot read `{}`: {reason}.", path.display()))
        })?;
        if let Some(folder) = self.in_place() {
            if path != folder {
                return Err(PipelineError::Invalid(
                    "Only the open folder is culled; open another folder instead.".into(),
                ));
            }
        } else if let Ok(Some(root)) = self.deps.settings.load_settings().map(|s| s.library_root)
            && (root.starts_with(path) || path.starts_with(&root))
        {
            return Err(PipelineError::Invalid(
                "Import from a folder outside the library folder.".into(),
            ));
        }
        let source = self.deps.store.add_source(path, watch)?;
        self.sync_watches();
        self.log(
            LogLevel::Info,
            None,
            None,
            &format!("Added import folder {}", path.display()),
        );
        self.request_scan(Some(source.id));
        Ok(source)
    }

    pub fn remove_source(&self, id: i64) -> Result<(), PipelineError> {
        let source = self.source(id)?;
        self.deps.store.remove_source(id)?;
        self.sync_watches();
        self.log(
            LogLevel::Info,
            None,
            None,
            &format!("Removed import folder {}", source.path.display()),
        );
        self.emit_progress(true);
        Ok(())
    }

    /// Sets the folder's own choice about deleting originals.
    pub fn set_delete_originals(
        &self,
        id: i64,
        choice: crate::originals::OriginalsChoice,
    ) -> Result<ImportSource, PipelineError> {
        self.source(id)?;
        self.deps
            .store
            .set_source_delete_originals(id, choice.to_option())?;
        self.source(id)
    }

    pub fn set_watch(&self, id: i64, watch: bool) -> Result<ImportSource, PipelineError> {
        self.source(id)?;
        self.deps.store.set_source_watch(id, watch)?;
        self.sync_watches();
        if watch {
            self.request_scan(Some(id));
        }
        self.source(id)
    }

    pub(super) fn source(&self, id: i64) -> Result<ImportSource, PipelineError> {
        self.deps
            .store
            .sources()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| PipelineError::Invalid(format!("There is no import folder {id}.")))
    }

    /// Asks the scanner to scan one source, or all.
    pub fn request_scan(&self, id: Option<i64>) {
        let mut shared = self.shared.lock().expect("pipeline lock");
        shared.scan_requests.insert(id);
        self.signal.notify_all();
    }
}
