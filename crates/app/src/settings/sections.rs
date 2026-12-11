//! Settings sections other than the critic's, with their defaults.

use super::*;

/// What **Clear folder…** may delete after keepers were copied out of a
/// folder culled in place (ADR-0014).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DeleteAfterCopy {
    /// Nothing: clearing is not offered.
    Never,
    /// Photos whose copy was verified (and is verified again first).
    #[default]
    Verified,
    /// Those, and photos you rejected.
    VerifiedAndRejects,
}

/// Whether to offer deleting the original files of imported photos
/// (ADR-0017); each import folder can override it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DeleteAfterImport {
    /// Originals are never touched.
    #[default]
    Never,
    /// When a folder is imported, offer to delete the originals whose copy
    /// was verified; nothing is deleted without confirmation.
    Ask,
    /// Delete each original as soon as its copy is imported and verified,
    /// so a library larger than the free space can still be imported.
    /// Permanent, and confirmed once when it is turned on.
    Immediately,
}

impl DeleteAfterImport {
    /// The name stored in the catalog for a folder's own choice.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Ask => "ask",
            Self::Immediately => "immediately",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        [Self::Never, Self::Ask, Self::Immediately]
            .into_iter()
            .find(|m| m.as_str() == name)
    }
}

/// Colour labels written to XMP sidecars, so tools without a pick flag
/// (darktable) show picks (`docs/reference/settings.rst`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct LabelSettings {
    /// For picks; `None` writes no label.
    pub pick: Option<ColorLabel>,
    /// For auto-picked photos, written when a folder is finished.
    pub auto_pick: Option<ColorLabel>,
}

impl Default for LabelSettings {
    fn default() -> Self {
        Self {
            pick: Some(ColorLabel::Green),
            auto_pick: Some(ColorLabel::Yellow),
        }
    }
}

/// A folder culled in place, for the list of recent folders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RecentFolder {
    #[ts(type = "string")]
    pub path: PathBuf,
    /// When it was last opened, in seconds since the Unix epoch.
    #[ts(type = "number")]
    pub opened_at: i64,
}

/// First-run guidance the user has seen (`docs/getting-started`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct OnboardingSettings {
    /// The culling tour was finished or skipped.
    pub tour_done: bool,
}

/// Auto-pick (`docs/features/library.rst`): the best photo of each series,
/// or a photo in none, is suggested as a keeper when its combined quality
/// is at least `min_quality` and nobody has closed eyes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct AutoPickSettings {
    pub enabled: bool,
    /// 0–1.
    pub min_quality: f64,
    /// Suggest rejecting photos of a series clearly worse than its best
    /// (`core::ranking::suggest_reject`).
    pub suggest_rejects: bool,
}

impl Default for AutoPickSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            min_quality: 0.5,
            suggest_rejects: true,
        }
    }
}

/// The personal aesthetic model (`docs/features/ai.rst`), learned from
/// the user's picks and rejects.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct TasteSettings {
    /// How much the personal score counts in the aesthetic score once
    /// learned, 0–1: 0 uses only the general score, 1 only the personal one.
    pub personal_weight: f64,
    /// Learn from the picks and rejects of every folder and the library
    /// (`true`), or only from the open one.
    pub shared: bool,
}

impl Default for TasteSettings {
    fn default() -> Self {
        Self {
            personal_weight: 0.5,
            shared: true,
        }
    }
}

/// Watched import folders (`docs/features/import.rst`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct ImportSettings {
    /// How often watched folders are scanned again, in minutes, 0–1440;
    /// 0 rescans only when the folder reports a change.
    pub rescan_minutes: u32,
}

impl Default for ImportSettings {
    fn default() -> Self {
        Self { rescan_minutes: 5 }
    }
}

/// Local AI settings (`docs/features/ai.rst`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct AiSettings {
    /// Hardware models run on.
    pub provider: ProviderChoice,
    /// Whether to find people and their poses, to split series by pose
    /// (`docs/features/ai.rst`).
    pub pose: bool,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: ProviderChoice::default(),
            pose: true,
        }
    }
}

/// How much each score counts when choosing the best photo of a series
/// (`docs/features/series.rst`). Only the ratios matter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct RankingSettings {
    pub sharpness: f64,
    pub exposure: f64,
    pub noise: f64,
    /// The aesthetic score (when the CLIP model ran).
    pub aesthetic: f64,
}

impl Default for RankingSettings {
    fn default() -> Self {
        // RankWeights::default(), written as f64 so it serializes exactly.
        Self {
            sharpness: 0.6,
            exposure: 0.3,
            noise: 0.1,
            aesthetic: 0.4,
        }
    }
}

impl RankingSettings {
    pub fn weights(self) -> RankWeights {
        RankWeights {
            sharpness: self.sharpness as f32,
            exposure: self.exposure as f32,
            noise: self.noise as f32,
            aesthetic: self.aesthetic as f32,
        }
    }
}

/// When photos form a series (`docs/features/series.rst`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct SeriesSettings {
    /// Kept for old settings files; time groups use `group_gap_seconds`.
    pub max_gap_seconds: u32,
    /// Most perceptual-hash bits a photo may differ from the series'
    /// latest photos, 0–32.
    pub max_distance: u32,
    /// Longest pause between consecutive photos of a time group, 1–86400 s.
    pub group_gap_seconds: u32,
    /// Farthest two consecutive photos with GPS may be apart within a time
    /// group, 10–100000 m.
    pub gps_jump_m: u32,
    /// Most degrees of mean joint-angle difference within one pose, 1–90.
    pub pose_max_deg: u32,
    /// Largest head-turn gap within one view angle, 1–90 degrees.
    pub view_max_yaw_deg: u32,
}

impl Default for SeriesSettings {
    fn default() -> Self {
        let d = SeriesThresholds::default();
        let h = HierarchySettings::default();
        Self {
            max_gap_seconds: d.max_gap_seconds,
            max_distance: d.max_distance,
            group_gap_seconds: h.group.gap_seconds,
            gps_jump_m: h.group.gps_jump_m as u32,
            pose_max_deg: h.pose_max_deg as u32,
            view_max_yaw_deg: h.view_max_yaw_deg as u32,
        }
    }
}

impl SeriesSettings {
    pub fn thresholds(self) -> SeriesThresholds {
        SeriesThresholds {
            max_gap_seconds: self.max_gap_seconds,
            max_distance: self.max_distance,
        }
    }

    pub fn hierarchy(self) -> HierarchySettings {
        HierarchySettings {
            group: GroupSettings {
                gap_seconds: self.group_gap_seconds,
                gps_jump_m: f64::from(self.gps_jump_m),
            },
            pose_max_deg: self.pose_max_deg as f32,
            view_max_yaw_deg: self.view_max_yaw_deg as f32,
            max_distance: self.max_distance,
            ..HierarchySettings::default()
        }
    }
}

/// How new XMP sidecars are named. Existing sidecars are always updated in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SidecarNaming {
    /// `IMG_0042.CR3.xmp`: read by darktable and digiKam.
    #[default]
    FileExtension,
    /// `IMG_0042.xmp`: read by Lightroom and Bridge.
    BaseName,
}
