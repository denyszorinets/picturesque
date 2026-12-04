//! People and their body pose (`docs/features/ai.rst`).
//!
//! RTMO finds every person and 17 keypoints each. The result keeps the
//! photo's main person: how much of the frame they fill and their keypoints,
//! from which series detection derives the pose and the view angle.

use std::sync::Arc;

use picturesque_core::pixels::RgbImage;
use picturesque_core::pose::{
    KEYPOINTS, Keypoint, POSE_SIZE, decode_people, main_person, pose_input,
};
use picturesque_core::series::PoseSig;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{AnalysisInput, Analyzer};
use crate::models::{LoadedModel, ModelService, POSE, POSE_FILE};
use crate::ports::catalog::AnalyzerId;
use crate::ports::inference::{InferenceEngine, Tensor};
use crate::ports::settings::SettingsStore;

/// The main person of a photo, as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MainPerson {
    /// Detector confidence, 0–1.
    pub score: f32,
    /// Share of the frame the person's box covers, 0–1.
    pub area: f32,
    /// Width over height of the analyzed image; 0 in results from before it
    /// was stored.
    #[serde(default)]
    pub aspect: f32,
    /// `[x, y, score]` per COCO keypoint; `x` and `y` are fractions of the
    /// photo's width and height.
    pub keypoints: Vec<[f32; 3]>,
}

impl MainPerson {
    /// The pose, if enough joints are visible to describe it. Keypoints are
    /// put back in the photo's proportions first, so angles are true.
    pub fn signature(&self) -> Option<PoseSig> {
        (self.aspect > 0.0).then_some(())?;
        PoseSig::from_keypoints(&self.points(self.aspect)?)
    }

    fn points(&self, aspect: f32) -> Option<[Keypoint; KEYPOINTS]> {
        let list: &[[f32; 3]; KEYPOINTS] = self.keypoints.as_slice().try_into().ok()?;
        Some(list.map(|[x, y, score]| Keypoint {
            x: x * aspect,
            y,
            score,
        }))
    }
}

/// The main person of an analysis result; `None` when the result has none
/// (or is not a pose result).
pub fn main_of(result: &Value) -> Option<MainPerson> {
    serde_json::from_value(result.get("main")?.clone()).ok()
}

/// Finds people and their keypoints.
pub struct PoseAnalyzer {
    model: LoadedModel,
    settings: Arc<dyn SettingsStore>,
}

impl PoseAnalyzer {
    pub const ID: AnalyzerId = AnalyzerId {
        name: "pose",
        version: 2,
    };

    pub fn new(
        models: Arc<ModelService>,
        engine: Arc<dyn InferenceEngine>,
        settings: Arc<dyn SettingsStore>,
    ) -> Self {
        Self {
            model: LoadedModel::new(models, engine, Arc::clone(&settings), POSE, POSE_FILE),
            settings,
        }
    }
}

impl std::fmt::Debug for PoseAnalyzer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PoseAnalyzer").finish_non_exhaustive()
    }
}

impl Analyzer for PoseAnalyzer {
    fn id(&self) -> AnalyzerId {
        Self::ID
    }

    fn ready(&self) -> bool {
        self.model.available()
            && self
                .settings
                .load_settings()
                .map(|s| s.ai.pose)
                .unwrap_or(true)
    }

    fn unavailable(&self) -> Option<String> {
        self.model.unavailable()
    }

    fn purpose(&self) -> &'static str {
        "people and poses"
    }

    fn analyze(&self, input: &AnalysisInput<'_>) -> Result<Value, String> {
        let image: &RgbImage = input.image;
        let (pixels, scale) = pose_input(image);
        let size = POSE_SIZE as usize;
        let outputs = self
            .model
            .get()?
            .run(vec![Tensor::f32("input", &[1, 3, size, size], pixels)])
            .map_err(|e| e.to_string())?;
        let output = |name: &str| {
            outputs
                .iter()
                .find(|t| t.name == name)
                .and_then(Tensor::as_f32)
                .ok_or_else(|| format!("the pose model has no output `{name}`"))
        };
        let people = decode_people(output("dets")?, output("keypoints")?, scale);
        let (w, h) = (image.width() as f32, image.height() as f32);
        let main = main_person(&people).map(|p| MainPerson {
            score: p.score,
            area: (p.area() / (w * h)).clamp(0.0, 1.0),
            aspect: w / h,
            keypoints: p
                .keypoints
                .iter()
                .map(|k| {
                    [
                        (k.x / w).clamp(0.0, 1.0),
                        (k.y / h).clamp(0.0, 1.0),
                        k.score,
                    ]
                })
                .collect(),
        });
        Ok(serde_json::json!({ "people": people.len(), "main": main }))
    }
}

#[cfg(test)]
mod tests {
    use picturesque_core::media::MediaFormat;
    use picturesque_core::photo::{Asset, Photo, PhotoAssets, PhotoId};

    use super::*;
    use crate::models::catalog;
    use crate::ports::events::NoEvents;
    use crate::ports::inference::{
        InferenceError, Model, ModelSource, Probe, Provider, ProviderChoice,
    };
    use crate::settings::tests::MemorySettings;
    use crate::settings::{AiSettings, Settings};
    use crate::testing::MemoryModelStore;

    /// Plays RTMO: one standing person with a bent right elbow, in model
    /// pixels.
    #[derive(Debug)]
    struct Scripted;

    impl Model for Scripted {
        fn provider(&self) -> Provider {
            Provider::Cpu
        }

        fn fallback(&self) -> Option<&str> {
            None
        }

        fn run(&self, inputs: Vec<Tensor>) -> Result<Vec<Tensor>, InferenceError> {
            assert_eq!(inputs[0].name, "input");
            assert_eq!(inputs[0].shape, [1, 3, 640, 640]);
            let mut points = [[0.0f32; 3]; KEYPOINTS];
            for (i, p) in [
                (5, [200.0, 60.0]),
                (6, [240.0, 60.0]),
                (7, [200.0, 100.0]),
                (8, [240.0, 100.0]),
                (9, [200.0, 140.0]),
                (10, [280.0, 100.0]),
                (11, [205.0, 150.0]),
                (12, [235.0, 150.0]),
                (13, [205.0, 200.0]),
                (14, [235.0, 200.0]),
                (15, [205.0, 250.0]),
                (16, [235.0, 250.0]),
            ] {
                points[i] = [p[0], p[1], 0.9];
            }
            let flat: Vec<f32> = points.iter().flatten().copied().collect();
            Ok(vec![
                Tensor::f32(
                    "dets",
                    &[1, 2, 5],
                    vec![
                        150.0, 20.0, 300.0, 280.0, 0.95, // the person
                        0.0, 0.0, 10.0, 10.0, 0.1, // noise
                    ],
                ),
                Tensor::f32("keypoints", &[1, 2, KEYPOINTS, 3], {
                    let mut all = flat;
                    all.extend(vec![0.0; KEYPOINTS * 3]);
                    all
                }),
            ])
        }
    }

    #[derive(Debug)]
    struct Engine;

    impl InferenceEngine for Engine {
        fn available(&self) -> Vec<Provider> {
            vec![Provider::Cpu]
        }

        fn load(
            &self,
            _: ModelSource<'_>,
            _: ProviderChoice,
        ) -> Result<Box<dyn Model>, InferenceError> {
            Ok(Box::new(Scripted))
        }

        fn probe(&self, _: ProviderChoice) -> Result<Probe, InferenceError> {
            unreachable!()
        }
    }

    fn photo() -> Photo {
        Photo {
            id: PhotoId(1),
            metadata: Default::default(),
            assets: PhotoAssets::new(vec![Asset {
                format: MediaFormat::Jpeg,
                path: "a.jpg".into(),
                size: 1,
                hash: crate::testing::fake_hash(b"a"),
            }])
            .unwrap(),
        }
    }

    fn analyzer(settings: Arc<MemorySettings>) -> (PoseAnalyzer, Arc<MemoryModelStore>) {
        let store = Arc::new(MemoryModelStore::default());
        let models = Arc::new(ModelService::new(
            catalog(),
            store.clone(),
            Arc::new(NoEvents),
        ));
        (PoseAnalyzer::new(models, Arc::new(Engine), settings), store)
    }

    #[test]
    fn finds_the_main_person_and_their_pose() {
        let (analyzer, store) = analyzer(Arc::new(MemorySettings::default()));
        assert!(
            !analyzer.ready(),
            "not ready before the model is downloaded"
        );
        store.install(&catalog().into_iter().find(|m| m.id == POSE).unwrap(), &[]);
        assert!(analyzer.ready());

        let image = RgbImage::filled(640, 320, [120, 110, 100]);
        let result = analyzer
            .analyze(&AnalysisInput {
                photo: &photo(),
                image: &image,
            })
            .unwrap();
        assert_eq!(result["people"], 1);
        let main = main_of(&result).unwrap();
        assert_eq!(main.score, 0.95);
        // The 640-pixel-wide photo fills the model input (scale 1): the
        // box is 150 × 260 pixels of 640 × 320.
        assert!((main.area - 150.0 * 260.0 / (640.0 * 320.0)).abs() < 1e-4);
        let sig = main.signature().unwrap();
        // Right elbow: shoulder (240, 60), elbow (240, 100), wrist (280,
        // 100) is a right angle; the left arm hangs straight.
        assert!((sig.angles[1].unwrap() - 90.0).abs() < 1.0, "{sig:?}");
        assert!((sig.angles[0].unwrap() - 180.0).abs() < 1.0);
    }

    #[test]
    fn the_setting_turns_it_off() {
        let settings = Arc::new(MemorySettings::default());
        let (analyzer, store) = analyzer(Arc::clone(&settings));
        store.install(&catalog().into_iter().find(|m| m.id == POSE).unwrap(), &[]);
        assert!(analyzer.ready());
        *settings.0.lock().unwrap() = Some(Settings {
            ai: AiSettings {
                pose: false,
                ..Default::default()
            },
            ..Default::default()
        });
        assert!(!analyzer.ready());
    }
}
