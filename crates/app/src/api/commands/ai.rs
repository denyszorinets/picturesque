//! Models, background analysis, taste and the critic.

use super::super::*;

/// The commands this module handles.
pub(in crate::api) const COMMANDS: &[&str] = &[
    "list_models",
    "install_model",
    "cancel_model",
    "remove_model",
    "taste_status",
    "background_critique_status",
    "critic_status",
    "get_critique",
    "critique_photo",
    "analysis_status",
    "prioritize_analysis",
    "reanalyze_photos",
];

impl Api {
    pub(in crate::api) fn ai_command(&self, command: &str, args: Value) -> Result<Value, ApiError> {
        match command {
            "list_models" => {
                no_args(command, &args)?;
                respond(self.models.list())
            }
            "install_model" => {
                let ModelArgs { id } = parse_args(command, args)?;
                respond(self.models.install(&id).map_err(model_error)?)
            }
            "cancel_model" => {
                let ModelArgs { id } = parse_args(command, args)?;
                respond(self.models.cancel(&id).map_err(model_error)?)
            }
            "remove_model" => {
                let ModelArgs { id } = parse_args(command, args)?;
                respond(self.models.remove(&id).map_err(model_error)?)
            }
            "taste_status" => {
                no_args(command, &args)?;
                respond(self.series.taste().status())
            }
            "background_critique_status" => {
                no_args(command, &args)?;
                respond(self.background_critic.status().map_err(catalog_error)?)
            }
            "critic_status" => {
                no_args(command, &args)?;
                respond(self.critic.status().map_err(catalog_error)?)
            }
            "get_critique" => {
                let PhotoArgs { photo_id } = parse_args(command, args)?;
                respond(
                    self.critic
                        .cached(PhotoId(photo_id))
                        .map_err(critique_error)?,
                )
            }
            "critique_photo" => {
                let CritiqueArgs { photo_id, refresh } = parse_args(command, args)?;
                let view = self
                    .critic
                    .critique(PhotoId(photo_id), refresh)
                    .map_err(critique_error)?;
                // The critique counts in the scores (`photo_score`).
                self.series.notify();
                respond(view)
            }
            "analysis_status" => {
                no_args(command, &args)?;
                respond(self.analysis.status())
            }
            "prioritize_analysis" => {
                let PrioritizeArgs { photo_ids } = parse_args(command, args)?;
                let ids: Vec<PhotoId> = photo_ids.into_iter().map(PhotoId).collect();
                self.analysis.prioritize(&ids);
                self.background_critic.prioritize(&ids);
                respond(self.analysis.status())
            }
            "reanalyze_photos" => {
                let ReanalyzeArgs { photo_ids } = if args.is_null() {
                    ReanalyzeArgs::default()
                } else {
                    parse_args(command, args)?
                };
                let ids: Option<Vec<PhotoId>> =
                    photo_ids.map(|ids| ids.into_iter().map(PhotoId).collect());
                let photos = self
                    .analysis
                    .reanalyze(ids.as_deref())
                    .map_err(catalog_error)?;
                respond(ReanalyzeResult {
                    photos,
                    waiting_for_models: self.analysis.waiting_for_models(),
                })
            }
            _ => Err(unknown_command(command)),
        }
    }
}
