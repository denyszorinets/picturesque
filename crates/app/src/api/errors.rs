//! API errors, and the mapping of each use case's errors onto them.

use super::*;

/// Category of an API failure. Transports map it to their own error form
/// (for example an HTTP status code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ApiErrorCode {
    UnknownCommand,
    InvalidArguments,
    /// The thing asked for (for example a photo) does not exist.
    NotFound,
    Internal,
}

/// Error returned by a command, serialized as `{ "code": ..., "message": ... }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ApiError {
    pub code: ApiErrorCode,
    pub message: String,
}

impl ApiError {
    pub fn new(code: ApiErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ApiErrorCode::Internal, message)
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

pub(super) fn unknown_command(command: &str) -> ApiError {
    ApiError::new(
        ApiErrorCode::UnknownCommand,
        format!("unknown command `{command}`"),
    )
}

pub(super) fn pipeline_error(e: PipelineError) -> ApiError {
    match e {
        PipelineError::Invalid(_) => ApiError::new(ApiErrorCode::InvalidArguments, e.to_string()),
        PipelineError::Catalog(e) => catalog_error(e),
    }
}

pub(super) fn export_error(e: ExportError) -> ApiError {
    match e {
        ExportError::Invalid(_) | ExportError::Busy => {
            ApiError::new(ApiErrorCode::InvalidArguments, e.to_string())
        }
        ExportError::Failed(_) => ApiError::internal(e.to_string()),
    }
}

pub(super) fn originals_error(e: crate::originals::OriginalsError) -> ApiError {
    use crate::originals::OriginalsError;
    match e {
        OriginalsError::Invalid(_) | OriginalsError::Busy => {
            ApiError::new(ApiErrorCode::InvalidArguments, e.to_string())
        }
        OriginalsError::Failed(_) => ApiError::internal(e.to_string()),
    }
}

pub(super) fn reject_delete_error(e: crate::reject_delete::RejectDeleteError) -> ApiError {
    use crate::reject_delete::RejectDeleteError;
    match e {
        RejectDeleteError::Invalid(_) | RejectDeleteError::Busy => {
            ApiError::new(ApiErrorCode::InvalidArguments, e.to_string())
        }
        RejectDeleteError::Catalog(e) => catalog_error(e),
    }
}

pub(super) fn rejects_error(e: RejectsError) -> ApiError {
    match e {
        RejectsError::Invalid(_) => ApiError::new(ApiErrorCode::InvalidArguments, e.to_string()),
        RejectsError::Catalog(e) => catalog_error(e),
    }
}

pub(super) fn search_error(e: SearchError) -> ApiError {
    match e {
        SearchError::Invalid(_) | SearchError::ModelMissing(_) => {
            ApiError::new(ApiErrorCode::InvalidArguments, e.to_string())
        }
        SearchError::Failed(_) => ApiError::internal(e.to_string()),
    }
}

pub(super) fn model_error(e: ModelError) -> ApiError {
    match e {
        ModelError::Unknown(_) => ApiError::new(ApiErrorCode::NotFound, e.to_string()),
        ModelError::Busy(_) => ApiError::new(ApiErrorCode::InvalidArguments, e.to_string()),
        ModelError::Storage(_) => ApiError::internal(e.to_string()),
    }
}

pub(super) fn catalog_error(e: crate::ports::catalog::CatalogError) -> ApiError {
    ApiError::internal(e.to_string())
}

pub(super) fn people_error(e: crate::people::PeopleError) -> ApiError {
    use crate::people::PeopleError;
    match e {
        PeopleError::NotFound(m) => ApiError::new(ApiErrorCode::NotFound, m),
        PeopleError::Invalid(m) => ApiError::new(ApiErrorCode::InvalidArguments, m),
        PeopleError::Catalog(e) => catalog_error(e),
    }
}

pub(super) fn clear_error(e: crate::clear::ClearError) -> ApiError {
    match e {
        crate::clear::ClearError::Invalid(msg) => {
            ApiError::new(ApiErrorCode::InvalidArguments, msg)
        }
        crate::clear::ClearError::Failed(msg) => ApiError::internal(msg),
    }
}

pub(super) fn critique_error(e: crate::critic::CritiqueError) -> ApiError {
    use crate::critic::CritiqueError;
    let code = match e {
        CritiqueError::Disabled => ApiErrorCode::InvalidArguments,
        CritiqueError::NotFound(_) => ApiErrorCode::NotFound,
        _ => ApiErrorCode::Internal,
    };
    ApiError::new(code, e.to_string())
}

pub(super) fn settings_error(e: SettingsError) -> ApiError {
    match e {
        SettingsError::Invalid(msg) => ApiError::new(ApiErrorCode::InvalidArguments, msg),
        SettingsError::Storage(e) => ApiError::internal(e.to_string()),
    }
}

/// Accepts a missing argument (`null`) or an empty object.
pub(super) fn no_args(command: &str, args: &Value) -> Result<(), ApiError> {
    match args {
        Value::Null => Ok(()),
        Value::Object(map) if map.is_empty() => Ok(()),
        _ => Err(ApiError::new(
            ApiErrorCode::InvalidArguments,
            format!("`{command}` takes no arguments"),
        )),
    }
}

pub(super) fn parse_args<T: DeserializeOwned>(command: &str, args: Value) -> Result<T, ApiError> {
    serde_json::from_value(args).map_err(|e| {
        ApiError::new(
            ApiErrorCode::InvalidArguments,
            format!("invalid arguments for `{command}`: {e}"),
        )
    })
}

pub(super) fn respond<T: Serialize>(result: T) -> Result<Value, ApiError> {
    serde_json::to_value(result).map_err(|e| ApiError::internal(format!("serialize result: {e}")))
}
