//! Persistent application settings.

use picturesque_core::clip::Embedding;
use picturesque_core::hash::ContentHash;

use crate::ports::catalog::CatalogError;
use crate::settings::Settings;

/// A pick or reject the personal taste model learns from, kept across
/// folders (`docs/features/ai.rst`).
#[derive(Debug, Clone, PartialEq)]
pub struct TasteExample {
    /// Content hash of the photo's primary file.
    pub hash: ContentHash,
    pub embedding: Embedding,
    pub picked: bool,
    /// Local capture time in seconds since the Unix epoch, for ordering.
    pub captured: Option<i64>,
}

/// Loads and saves [`Settings`]. Stored in the catalog database.
pub trait SettingsStore: Send + Sync {
    /// Saved settings, or defaults when nothing has been saved yet.
    fn load_settings(&self) -> Result<Settings, CatalogError>;

    fn save_settings(&self, settings: &Settings) -> Result<(), CatalogError>;

    /// Every taste example kept across folders. A store without a shared
    /// home keeps none.
    fn taste_examples(&self) -> Result<Vec<TasteExample>, CatalogError> {
        Ok(Vec::new())
    }

    /// Adds or updates `examples` and forgets the examples with the hashes
    /// in `forget`, in one step.
    fn sync_taste_examples(
        &self,
        _examples: &[TasteExample],
        _forget: &[ContentHash],
    ) -> Result<(), CatalogError> {
        Ok(())
    }
}
