//! Export, rejects, sidecars, and finishing or clearing a folder.

use super::super::*;

/// The commands this module handles.
pub(in crate::api) const COMMANDS: &[&str] = &[
    "start_export",
    "export_status",
    "cancel_export",
    "plan_reject_move",
    "move_rejects",
    "undo_reject_move",
    "plan_delete_rejects",
    "delete_rejects",
    "delete_rejects_status",
    "cancel_delete_rejects",
    "forget_deleted_rejects",
    "clear_plan",
    "clear_folder",
    "finish_status",
    "finish_folder",
    "sidecar_status",
];

impl Api {
    pub(in crate::api) fn output_command(
        &self,
        command: &str,
        args: Value,
    ) -> Result<Value, ApiError> {
        match command {
            "start_export" => {
                let export: ExportArgs = parse_args(command, args)?;
                respond(self.export.start(export).map_err(export_error)?)
            }
            "export_status" => {
                no_args(command, &args)?;
                respond(self.export.status())
            }
            "cancel_export" => {
                no_args(command, &args)?;
                respond(self.export.cancel())
            }
            "plan_reject_move" => {
                no_args(command, &args)?;
                respond(self.rejects.plan().map_err(rejects_error)?)
            }
            "move_rejects" => {
                no_args(command, &args)?;
                respond(self.rejects.move_rejects().map_err(rejects_error)?)
            }
            "undo_reject_move" => {
                let UndoRejectMoveArgs { batch } = parse_args(command, args)?;
                respond(self.rejects.undo(batch).map_err(rejects_error)?)
            }
            "plan_delete_rejects" => {
                no_args(command, &args)?;
                respond(self.reject_delete.plan().map_err(reject_delete_error)?)
            }
            "delete_rejects" => {
                let args: crate::reject_delete::DeleteRejectsArgs = parse_args(command, args)?;
                respond(
                    self.reject_delete
                        .start(args)
                        .map_err(reject_delete_error)?,
                )
            }
            "delete_rejects_status" => {
                no_args(command, &args)?;
                respond(self.reject_delete.status())
            }
            "cancel_delete_rejects" => {
                no_args(command, &args)?;
                respond(self.reject_delete.cancel())
            }
            "forget_deleted_rejects" => {
                no_args(command, &args)?;
                respond(
                    self.pipeline
                        .forget_deleted_rejects()
                        .map_err(pipeline_error)?,
                )
            }
            "clear_plan" => {
                no_args(command, &args)?;
                respond(self.clear.plan().map_err(clear_error)?)
            }
            "clear_folder" => {
                no_args(command, &args)?;
                let result = self.clear.clear().map_err(clear_error)?;
                // Deleted photos leave their series and the search index.
                self.series.notify();
                self.embeddings.invalidate();
                respond(result)
            }
            "finish_status" => {
                no_args(command, &args)?;
                respond(self.finish.status().map_err(catalog_error)?)
            }
            "finish_folder" => {
                no_args(command, &args)?;
                respond(self.finish.finish().map_err(catalog_error)?)
            }
            "sidecar_status" => {
                no_args(command, &args)?;
                respond(self.sidecars.status())
            }
            _ => Err(unknown_command(command)),
        }
    }
}
