//! Browsing and deciding: photos, decisions, series, search.

use super::super::*;

/// The commands this module handles.
pub(in crate::api) const COMMANDS: &[&str] = &[
    "query_photos",
    "get_photo",
    "set_decisions",
    "photo_facets",
    "library_insights",
    "library_stats",
    "similar_photos",
    "search_photos",
    "photo_series",
    "edit_series",
    "choose_best",
    "people",
    "rename_person",
    "merge_people",
    "unmerge_person",
];

impl Api {
    pub(in crate::api) fn library_command(
        &self,
        command: &str,
        args: Value,
    ) -> Result<Value, ApiError> {
        match command {
            "query_photos" => {
                let query: PhotoQuery = parse_args(
                    command,
                    if args.is_null() {
                        Value::Object(Default::default())
                    } else {
                        args
                    },
                )?;
                query
                    .validate()
                    .map_err(|m| ApiError::new(ApiErrorCode::InvalidArguments, m))?;
                respond(self.catalog.query(&query).map_err(catalog_error)?)
            }
            "get_photo" => {
                let PhotoArgs { photo_id } = parse_args(command, args)?;
                let id = PhotoId(photo_id);
                let photo = self
                    .catalog
                    .photo(id)
                    .map_err(catalog_error)?
                    .ok_or_else(|| {
                        ApiError::new(
                            ApiErrorCode::NotFound,
                            format!("There is no photo {photo_id}."),
                        )
                    })?;
                let decision = self.catalog.decision(id).map_err(catalog_error)?;
                let mut detail = PhotoDetail::new(&photo, decision);
                let analyzed = self.analyzed(id)?;
                detail.quality = analyzed.quality;
                detail.aesthetic = analyzed.aesthetic;
                detail.taste = analyzed.taste;
                detail.critique_score = analyzed.critique;
                detail.faces = analyzed.faces.clone();
                detail.people = self.people.photo_people(id).map_err(catalog_error)?;
                detail.score = analyzed.score;
                let series = self.series.view(id).map_err(catalog_error)?;
                let best = match series.best_photo_id {
                    Some(best) if best != photo_id => Some(self.analyzed(PhotoId(best))?),
                    _ => None,
                };
                let place = series.best_photo_id.map(|best_id| SeriesPlace {
                    rank: series
                        .ranking
                        .iter()
                        .position(|r| r.photo_id == photo_id)
                        .map_or(series.photo_ids.len(), |i| i + 1),
                    size: series.photo_ids.len(),
                    is_best: best_id == photo_id,
                    best_chosen: series.best_chosen,
                    best: best.as_ref().map(Analyzed::signals).unwrap_or_default(),
                });
                detail.reasons = explain::reasons(analyzed.signals(), place);
                respond(detail)
            }
            "set_decisions" => {
                let SetDecisionsArgs { changes } = parse_args(command, args)?;
                let decisions = self.set_decisions(&changes)?;
                self.sidecars.notify();
                // Rejected photos are never chosen as best, nor critiqued in
                // the background.
                self.series.notify();
                self.background_critic.wake();
                respond(decisions)
            }
            "people" => {
                let args: PeopleArgs = if args.is_null() {
                    PeopleArgs::default()
                } else {
                    parse_args(command, args)?
                };
                if let Some(f) = &args.filter {
                    f.validate()
                        .map_err(|m| ApiError::new(ApiErrorCode::InvalidArguments, m))?;
                }
                respond(self.people.people(&args).map_err(catalog_error)?)
            }
            "rename_person" => {
                let args: RenamePersonArgs = parse_args(command, args)?;
                self.people.rename(&args).map_err(people_error)?;
                Ok(Value::Null)
            }
            "merge_people" => {
                let args: MergePeopleArgs = parse_args(command, args)?;
                self.people.merge(&args).map_err(people_error)?;
                Ok(Value::Null)
            }
            "unmerge_person" => {
                let args: UnmergePersonArgs = parse_args(command, args)?;
                self.people.unmerge(&args).map_err(people_error)?;
                Ok(Value::Null)
            }
            "photo_facets" => {
                let FacetsArgs { filter } = if args.is_null() {
                    FacetsArgs::default()
                } else {
                    parse_args(command, args)?
                };
                if let Some(f) = &filter {
                    f.validate()
                        .map_err(|m| ApiError::new(ApiErrorCode::InvalidArguments, m))?;
                }
                respond(
                    self.catalog
                        .facets(filter.as_ref())
                        .map_err(catalog_error)?,
                )
            }
            "library_insights" => {
                no_args(command, &args)?;
                respond(crate::insights::library_insights(&*self.catalog).map_err(catalog_error)?)
            }
            "library_stats" => {
                no_args(command, &args)?;
                respond(crate::stats::summarize(
                    self.catalog.gear_usage().map_err(catalog_error)?,
                ))
            }
            "similar_photos" => {
                let SimilarArgs { photo_id, limit } = parse_args(command, args)?;
                let limit = limit.unwrap_or(DEFAULT_LIMIT);
                if !(1..=MAX_LIMIT).contains(&limit) {
                    return Err(ApiError::new(
                        ApiErrorCode::InvalidArguments,
                        format!("`limit` must be 1-{MAX_LIMIT}."),
                    ));
                }
                self.require_photo(photo_id)?;
                respond(
                    self.embeddings
                        .similar(PhotoId(photo_id), limit)
                        .map_err(catalog_error)?,
                )
            }
            "search_photos" => {
                let SearchArgs { text, limit } = parse_args(command, args)?;
                respond(
                    self.search
                        .search(&text, limit.unwrap_or(SEARCH_LIMIT))
                        .map_err(search_error)?,
                )
            }
            "photo_series" => {
                let PhotoArgs { photo_id } = parse_args(command, args)?;
                self.require_photo(photo_id)?;
                respond(self.series.view(PhotoId(photo_id)).map_err(catalog_error)?)
            }
            "edit_series" => {
                let EditSeriesArgs {
                    photo_id,
                    edit,
                    level,
                } = parse_args(command, args)?;
                self.require_photo(photo_id)?;
                respond(
                    self.series
                        .edit(PhotoId(photo_id), level.into(), edit.map(Into::into))
                        .map_err(catalog_error)?,
                )
            }
            "choose_best" => {
                let ChooseBestArgs { photo_id, best } = parse_args(command, args)?;
                self.require_photo(photo_id)?;
                respond(
                    self.series
                        .choose_best(PhotoId(photo_id), best)
                        .map_err(catalog_error)?,
                )
            }
            _ => Err(unknown_command(command)),
        }
    }
}
