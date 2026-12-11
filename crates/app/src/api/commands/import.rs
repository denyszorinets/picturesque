//! Import sources, the import pipeline, and deleting originals.

use super::super::*;

/// The commands this module handles.
pub(in crate::api) const COMMANDS: &[&str] = &[
    "list_import_sources",
    "add_import_source",
    "remove_import_source",
    "set_import_source_delete_originals",
    "delete_originals_offers",
    "delete_originals_plan",
    "delete_originals",
    "delete_originals_status",
    "cancel_delete_originals",
    "set_import_source_watch",
    "scan_import_sources",
    "pipeline_status",
    "pipeline_jobs",
    "pipeline_log",
    "retry_failed_imports",
];

impl Api {
    pub(in crate::api) fn import_command(
        &self,
        command: &str,
        args: Value,
    ) -> Result<Value, ApiError> {
        match command {
            "list_import_sources" => {
                no_args(command, &args)?;
                respond(self.pipeline.sources().map_err(pipeline_error)?)
            }
            "add_import_source" => {
                let AddSourceArgs {
                    path,
                    watch,
                    delete_originals,
                } = parse_args(command, args)?;
                let mut source = self
                    .pipeline
                    .add_source(&path, watch.unwrap_or(true))
                    .map_err(pipeline_error)?;
                if let Some(choice) = delete_originals {
                    source = self
                        .pipeline
                        .set_delete_originals(source.id, choice)
                        .map_err(pipeline_error)?;
                }
                respond(source)
            }
            "remove_import_source" => {
                let SourceArgs { id } = parse_args(command, args)?;
                self.pipeline.remove_source(id).map_err(pipeline_error)?;
                respond(self.pipeline.sources().map_err(pipeline_error)?)
            }
            "set_import_source_delete_originals" => {
                let SourceOriginalsArgs { id, choice } = parse_args(command, args)?;
                let source = self
                    .pipeline
                    .set_delete_originals(id, choice)
                    .map_err(pipeline_error)?;
                if choice == OriginalsChoice::Immediately {
                    self.clear_leftover_originals();
                }
                respond(source)
            }
            "delete_originals_offers" => {
                no_args(command, &args)?;
                respond(self.originals.offers().map_err(originals_error)?)
            }
            "delete_originals_plan" => {
                let OriginalsPlanArgs { source_id } = parse_args(command, args)?;
                respond(self.originals.plan(source_id).map_err(originals_error)?)
            }
            "delete_originals" => {
                let OriginalsArgs {
                    source_id,
                    through_job_id,
                } = parse_args(command, args)?;
                respond(
                    self.originals
                        .start(source_id, through_job_id)
                        .map_err(originals_error)?,
                )
            }
            "delete_originals_status" => {
                no_args(command, &args)?;
                respond(self.originals.status())
            }
            "cancel_delete_originals" => {
                no_args(command, &args)?;
                respond(self.originals.cancel())
            }
            "set_import_source_watch" => {
                let SourceWatchArgs { id, watch } = parse_args(command, args)?;
                respond(self.pipeline.set_watch(id, watch).map_err(pipeline_error)?)
            }
            "scan_import_sources" => {
                let ScanArgs { id } = if args.is_null() {
                    ScanArgs::default()
                } else {
                    parse_args(command, args)?
                };
                self.pipeline.request_scan(id);
                respond(self.pipeline.status())
            }
            "pipeline_status" => {
                no_args(command, &args)?;
                respond(self.pipeline.status())
            }
            "pipeline_jobs" => {
                let JobsArgs {
                    filter,
                    limit,
                    before,
                } = if args.is_null() {
                    JobsArgs::default()
                } else {
                    parse_args(command, args)?
                };
                let view = self.thumbnails.pair_view().unwrap_or_default();
                let details = |id: PhotoId| {
                    let thumbnail = self
                        .catalog
                        .photo(id)
                        .ok()
                        .flatten()
                        .is_some_and(|p| self.thumbnails.has_grid(&p, view));
                    (thumbnail, self.analysis.progress_of(id))
                };
                respond(
                    self.pipeline
                        .jobs(
                            filter.unwrap_or_default(),
                            limit.unwrap_or(100),
                            before,
                            &details,
                        )
                        .map_err(pipeline_error)?,
                )
            }
            "pipeline_log" => {
                let LogArgs {
                    min_level,
                    limit,
                    before,
                } = if args.is_null() {
                    LogArgs::default()
                } else {
                    parse_args(command, args)?
                };
                respond(
                    self.pipeline
                        .log_entries(
                            min_level.unwrap_or(LogLevel::Info),
                            limit.unwrap_or(200),
                            before,
                        )
                        .map_err(pipeline_error)?,
                )
            }
            "retry_failed_imports" => {
                let RetryArgs { ids } = if args.is_null() {
                    RetryArgs::default()
                } else {
                    parse_args(command, args)?
                };
                self.pipeline
                    .retry(ids.as_deref())
                    .map_err(pipeline_error)?;
                respond(self.pipeline.status())
            }
            _ => Err(unknown_command(command)),
        }
    }
}
