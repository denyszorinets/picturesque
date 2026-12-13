//! Settings, path templates, and app-wide status.

use super::super::*;

/// The commands this module handles.
pub(in crate::api) const COMMANDS: &[&str] = &[
    "app_info",
    "get_settings",
    "update_settings",
    "template_presets",
    "preview_template",
    "ai_status",
    "report_activity",
];

impl Api {
    pub(in crate::api) fn general_command(
        &self,
        command: &str,
        args: Value,
    ) -> Result<Value, ApiError> {
        match command {
            "app_info" => {
                no_args(command, &args)?;
                respond(info::app_info())
            }
            "get_settings" => {
                no_args(command, &args)?;
                respond(self.settings.get().map_err(settings_error)?)
            }
            "update_settings" => {
                let update: SettingsUpdate = parse_args(command, args)?;
                let series_changed = update.series.is_some()
                    || update.ranking.is_some()
                    || update.auto_pick.is_some()
                    || update.taste.is_some()
                    || update.critic.is_some();
                let critic_changed = update.critic.is_some() || update.ai.is_some();
                let deletes_now =
                    update.delete_after_import == Some(DeleteAfterImport::Immediately);
                let settings = self.settings.update(update).map_err(settings_error)?;
                if deletes_now {
                    self.clear_leftover_originals();
                }
                if series_changed {
                    self.series.recompute().map_err(catalog_error)?;
                }
                if critic_changed {
                    self.background_critic.wake();
                }
                respond(settings)
            }
            "template_presets" => {
                no_args(command, &args)?;
                respond(templates::presets())
            }
            "preview_template" => {
                let args: PreviewTemplateArgs = parse_args(command, args)?;
                respond(templates::preview(&args.template))
            }
            "report_activity" => {
                no_args(command, &args)?;
                self.activity.touch();
                respond(Value::Null)
            }
            "ai_status" => {
                no_args(command, &args)?;
                respond(self.ai.status().map_err(catalog_error)?)
            }
            _ => Err(unknown_command(command)),
        }
    }
}
