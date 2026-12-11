//! Settings of the AI critic: presets, intensity, engine and their validation.

use super::*;

/// Photo critiques from a local vision-language model (ADR-0016,
/// `docs/features/ai.rst`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct CriticSettings {
    pub enabled: bool,
    /// Which model writes critiques.
    pub backend: CriticEngine,
    /// Base address of an OpenAI-compatible API (`server` backend).
    pub server: String,
    pub model: String,
    /// Who the critique is written for: how strict, how simple.
    pub preset: CriticPreset,
    /// What the model judges (the custom rubric); `null` uses the default
    /// rubric. Independent of the preset.
    pub rubric: Option<String>,
    /// Critique the whole library in the background.
    pub background: bool,
    /// How hard the background critic may use the computer.
    pub intensity: CriticIntensity,
    /// How much critiques count in the aesthetic score, 0–1.
    pub score_weight: f64,
    /// How far a RAW original's critique rating moves toward the rating it
    /// could reach after editing, 0–1; 0 turns it off.
    pub potential_weight: f64,
}

/// Who a critique is written for (`docs/features/ai.rst`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CriticPreset {
    /// A strict juror; the original critic.
    #[default]
    Professional,
    /// A demanding but fair coach for an enthusiast.
    Amateur,
    /// An encouraging teacher in plain language.
    Beginner,
}

impl CriticPreset {
    /// The serialized name; part of the stored critique key, so it must not
    /// change.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Professional => "professional",
            Self::Amateur => "amateur",
            Self::Beginner => "beginner",
        }
    }
}

/// How hard the background critic may use the computer
/// (`docs/features/ai.rst`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CriticIntensity {
    /// Low priority and half the processor; pauses while importing or
    /// analyzing, and on battery power.
    #[default]
    Gentle,
    /// Full speed, but only after a few minutes without using the app.
    WhenIdle,
    /// Full speed whenever enabled.
    Full,
}

/// Where critiques come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CriticEngine {
    /// The downloaded Qwen3-VL model, run by the app's helper.
    #[default]
    Builtin,
    /// A local server the user runs (Ollama, llama.cpp, LM Studio).
    Server,
}

impl Default for CriticSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            backend: CriticEngine::Builtin,
            server: crate::critic::DEFAULT_SERVER.into(),
            model: crate::critic::DEFAULT_MODEL.into(),
            preset: CriticPreset::Professional,
            rubric: None,
            background: false,
            intensity: CriticIntensity::Gentle,
            score_weight: 0.25,
            potential_weight: 0.15,
        }
    }
}

impl CriticSettings {
    /// Longest rubric accepted.
    pub const MAX_RUBRIC: usize = 4_000;

    /// The rubric in use.
    pub fn rubric(&self) -> &str {
        self.rubric
            .as_deref()
            .filter(|r| !r.trim().is_empty())
            .unwrap_or(crate::critic::DEFAULT_RUBRIC)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if !(self.server.starts_with("http://") || self.server.starts_with("https://")) {
            return Err(format!(
                "The critic's server must be an http:// or https:// address, got `{}`.",
                self.server
            ));
        }
        if self.model.trim().is_empty() {
            return Err("Choose a model for critiques.".into());
        }
        if !(0.0..=1.0).contains(&self.score_weight) {
            return Err(format!(
                "The critique's share of the aesthetic score must be 0–100%, got {}%.",
                (self.score_weight * 100.0).round()
            ));
        }
        if !(0.0..=1.0).contains(&self.potential_weight) {
            return Err(format!(
                "The RAW potential's share of the critique rating must be 0–100%, got {}%.",
                (self.potential_weight * 100.0).round()
            ));
        }
        if self
            .rubric
            .as_ref()
            .is_some_and(|r| r.chars().count() > Self::MAX_RUBRIC)
        {
            return Err(format!(
                "The rubric is too long: at most {} characters.",
                Self::MAX_RUBRIC
            ));
        }
        Ok(())
    }
}
