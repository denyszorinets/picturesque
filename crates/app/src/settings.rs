//! Library settings: where the Clean library lives and how it is organized.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use picturesque_core::photo::PairView;
use picturesque_core::ranking::RankWeights;
use picturesque_core::series::{GroupSettings, HierarchySettings, SeriesThresholds};
use picturesque_core::template::PathTemplate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ports::catalog::{CatalogError, PhotoCatalog};
use crate::ports::fs::FileSystem;
use crate::ports::inference::ProviderChoice;
use crate::ports::settings::SettingsStore;
use crate::ports::sidecars::ColorLabel;

/// Folder structure used until the user picks another template (the first
/// preset): `2026/2026-10-12/IMG_0042.CR3`.
pub const DEFAULT_PATH_TEMPLATE: &str = picturesque_core::template::PRESETS[0].template;

/// User settings. Missing fields in stored settings take their defaults,
/// so new settings can be added without a migration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct Settings {
    /// Root folder of the Clean library; unset until the user chooses one.
    #[ts(type = "string | null")]
    pub library_root: Option<PathBuf>,
    /// Template for paths inside the library.
    pub path_template: String,
    /// How new XMP sidecars are named.
    pub sidecar_naming: SidecarNaming,
    /// When photos form a series.
    pub series: SeriesSettings,
    /// How the best photo of a series is chosen.
    pub ranking: RankingSettings,
    /// Local AI models.
    pub ai: AiSettings,
    /// Watched import folders.
    pub import: ImportSettings,
    /// Which photos the app marks as keepers.
    pub auto_pick: AutoPickSettings,
    /// How much the user's own taste counts in the aesthetic score.
    pub taste: TasteSettings,
    /// Photo critiques from a local vision-language model.
    pub critic: CriticSettings,
    /// What the user has already been shown.
    pub onboarding: OnboardingSettings,
    /// The folder being culled in place, reopened at startup; `None` while
    /// working in the library (ADR-0013). In a folder session,
    /// `library_root` is this folder.
    #[ts(type = "string | null")]
    pub open_folder: Option<PathBuf>,
    /// Folders culled in place, most recently opened first.
    pub recent_folders: Vec<RecentFolder>,
    /// Colour labels written to sidecars.
    pub labels: LabelSettings,
    /// What clearing a folder after copying may delete (ADR-0014).
    pub delete_after_copy: DeleteAfterCopy,
    /// Whether to offer deleting originals once imported (ADR-0017).
    pub delete_after_import: DeleteAfterImport,
    /// Which file of a RAW+JPEG pair the grid and loupe show.
    #[ts(type = "\"image\" | \"raw\"")]
    pub pair_view: PairView,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            library_root: None,
            path_template: DEFAULT_PATH_TEMPLATE.to_owned(),
            sidecar_naming: SidecarNaming::default(),
            series: SeriesSettings::default(),
            ranking: RankingSettings::default(),
            ai: AiSettings::default(),
            import: ImportSettings::default(),
            auto_pick: AutoPickSettings::default(),
            taste: TasteSettings::default(),
            critic: CriticSettings::default(),
            onboarding: OnboardingSettings::default(),
            open_folder: None,
            recent_folders: Vec::new(),
            labels: LabelSettings::default(),
            delete_after_copy: DeleteAfterCopy::default(),
            delete_after_import: DeleteAfterImport::default(),
            pair_view: PairView::default(),
        }
    }
}

/// A change to some settings; absent fields are left as they are.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct SettingsUpdate {
    #[ts(type = "string | null", optional)]
    pub library_root: Option<PathBuf>,
    #[ts(optional)]
    pub path_template: Option<String>,
    #[ts(optional)]
    pub sidecar_naming: Option<SidecarNaming>,
    #[ts(optional)]
    pub series: Option<SeriesSettings>,
    #[ts(optional)]
    pub ranking: Option<RankingSettings>,
    #[ts(optional)]
    pub ai: Option<AiSettings>,
    #[ts(optional)]
    pub import: Option<ImportSettings>,
    #[ts(optional)]
    pub auto_pick: Option<AutoPickSettings>,
    #[ts(optional)]
    pub taste: Option<TasteSettings>,
    #[ts(optional)]
    pub critic: Option<CriticSettings>,
    #[ts(optional)]
    pub onboarding: Option<OnboardingSettings>,
    #[ts(optional)]
    pub labels: Option<LabelSettings>,
    #[ts(optional)]
    pub delete_after_copy: Option<DeleteAfterCopy>,
    #[ts(optional)]
    pub delete_after_import: Option<DeleteAfterImport>,
    #[ts(type = "\"image\" | \"raw\"", optional)]
    pub pair_view: Option<PairView>,
}

/// Why settings could not be read or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    /// The requested change is not valid; the message says why and what to do.
    Invalid(String),
    Storage(CatalogError),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(msg) => f.write_str(msg),
            Self::Storage(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for SettingsError {}

impl From<CatalogError> for SettingsError {
    fn from(e: CatalogError) -> Self {
        Self::Storage(e)
    }
}

/// Reads and validates changes to [`Settings`].
pub struct SettingsService {
    store: Arc<dyn SettingsStore>,
    fs: Arc<dyn FileSystem>,
    catalog: Arc<dyn PhotoCatalog>,
}

impl fmt::Debug for SettingsService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingsService").finish_non_exhaustive()
    }
}

impl SettingsService {
    pub fn new(
        store: Arc<dyn SettingsStore>,
        fs: Arc<dyn FileSystem>,
        catalog: Arc<dyn PhotoCatalog>,
    ) -> Self {
        Self { store, fs, catalog }
    }

    pub fn get(&self) -> Result<Settings, SettingsError> {
        Ok(self.store.load_settings()?)
    }

    /// Validates and saves `update`, returning the resulting settings.
    /// Nothing is saved if any field is invalid.
    pub fn update(&self, update: SettingsUpdate) -> Result<Settings, SettingsError> {
        let mut settings = self.store.load_settings()?;
        if let Some(root) = update.library_root {
            // Photo paths are relative to the library folder: pointing it
            // elsewhere would break every photo already in the catalog.
            if let Some(current) = &settings.library_root
                && *current != root
            {
                let photos = self.catalog.photo_count()?;
                if photos > 0 {
                    return Err(SettingsError::Invalid(format!(
                        "The library in `{}` already has {photos} photos; choosing a different library folder is not supported yet.",
                        current.display()
                    )));
                }
            }
            if !crate::ports::fs::is_absolute(&root) {
                return Err(SettingsError::Invalid(format!(
                    "The library folder must be an absolute path, got `{}`.",
                    root.display()
                )));
            }
            self.fs.probe_writable_dir(&root).map_err(|reason| {
                SettingsError::Invalid(format!(
                    "Cannot use `{}` as the library folder: {reason}. Choose an existing folder you can write to.",
                    root.display()
                ))
            })?;
            settings.library_root = Some(root);
        }
        if let Some(template) = update.path_template {
            let parsed = PathTemplate::parse(&template)
                .map_err(|e| SettingsError::Invalid(e.to_string()))?;
            settings.path_template = parsed.as_str().to_owned();
        }
        if let Some(naming) = update.sidecar_naming {
            settings.sidecar_naming = naming;
        }
        if let Some(series) = update.series {
            for (value, range, what) in [
                (
                    series.max_gap_seconds,
                    1..=3600,
                    "The longest pause in a series",
                ),
                (
                    series.group_gap_seconds,
                    1..=86_400,
                    "The longest pause in a time group",
                ),
                (
                    series.gps_jump_m,
                    10..=100_000,
                    "The GPS jump of a time group",
                ),
                (series.pose_max_deg, 1..=90, "The pose tolerance"),
                (series.view_max_yaw_deg, 1..=90, "The view angle tolerance"),
            ] {
                if !range.contains(&value) {
                    return Err(SettingsError::Invalid(format!(
                        "{what} must be {}–{}, got {value}.",
                        range.start(),
                        range.end()
                    )));
                }
            }
            if series.max_distance > 32 {
                return Err(SettingsError::Invalid(format!(
                    "The similarity limit for series must be 0–32, got {}.",
                    series.max_distance
                )));
            }
            settings.series = series;
        }
        if let Some(ranking) = update.ranking {
            if !ranking.weights().is_valid() {
                return Err(SettingsError::Invalid(
                    "Ranking weights must be zero or more, and at least one must be above zero."
                        .into(),
                ));
            }
            settings.ranking = ranking;
        }
        if let Some(ai) = update.ai {
            settings.ai = ai;
        }
        if let Some(import) = update.import {
            if import.rescan_minutes > 1440 {
                return Err(SettingsError::Invalid(format!(
                    "Watched folders must be rescanned at least once a day (0–1440 minutes), got {}.",
                    import.rescan_minutes
                )));
            }
            settings.import = import;
        }
        if let Some(auto_pick) = update.auto_pick {
            if !(0.0..=1.0).contains(&auto_pick.min_quality) {
                return Err(SettingsError::Invalid(format!(
                    "The auto-pick quality must be 0–100%, got {}%.",
                    (auto_pick.min_quality * 100.0).round()
                )));
            }
            settings.auto_pick = auto_pick;
        }
        if let Some(taste) = update.taste {
            if !(0.0..=1.0).contains(&taste.personal_weight) {
                return Err(SettingsError::Invalid(format!(
                    "Your taste's share of the aesthetic score must be 0–100%, got {}%.",
                    (taste.personal_weight * 100.0).round()
                )));
            }
            settings.taste = taste;
        }
        if let Some(critic) = update.critic {
            critic.validate().map_err(SettingsError::Invalid)?;
            settings.critic = critic;
        }
        if let Some(onboarding) = update.onboarding {
            settings.onboarding = onboarding;
        }
        if let Some(labels) = update.labels {
            settings.labels = labels;
        }
        if let Some(mode) = update.delete_after_import {
            settings.delete_after_import = mode;
        }
        if let Some(mode) = update.delete_after_copy {
            settings.delete_after_copy = mode;
        }
        if let Some(view) = update.pair_view {
            settings.pair_view = view;
        }
        self.store.save_settings(&settings)?;
        Ok(settings)
    }
}

mod critic;
mod sections;
#[cfg(test)]
pub(crate) mod tests;
pub use critic::*;
pub use sections::*;
