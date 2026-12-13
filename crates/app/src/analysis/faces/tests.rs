use std::sync::Arc;

use picturesque_core::media::MediaFormat;
use picturesque_core::photo::{Asset, Photo, PhotoAssets, PhotoId};

use super::*;
use crate::models::catalog;
use crate::ports::events::NoEvents;
use crate::ports::inference::{
    InferenceError, Model, ModelSource, Probe, Provider, ProviderChoice,
};
use crate::settings::tests::MemorySettings;
use crate::testing::MemoryModelStore;

/// Plays YuNet (one face in grid cell 21 of stride 32, found with
/// `score`) and the face mesh (eyes with the given aspect ratio, face
/// present with the `presence` logit).
#[derive(Debug, Clone, Copy)]
struct Scripted {
    eye_ratio: f32,
    score: f32,
    presence: f32,
}

/// A clear human face.
const PERSON: Scripted = Scripted {
    eye_ratio: 0.3,
    score: 0.92,
    presence: 24.0,
};

impl Model for Scripted {
    fn provider(&self) -> Provider {
        Provider::Cpu
    }

    fn fallback(&self) -> Option<&str> {
        None
    }

    fn run(&self, inputs: Vec<Tensor>) -> Result<Vec<Tensor>, InferenceError> {
        if inputs[0].name == "input" {
            let mut out = Vec::new();
            for stride in [8usize, 16, 32] {
                let n = (640 / stride).pow(2);
                let mut cls = vec![0.0; n];
                let mut bbox = vec![0.0; n * 4];
                if stride == 32 {
                    cls[21] = self.score;
                    // A 128-pixel face.
                    bbox[21 * 4 + 2] = 4.0f32.ln();
                    bbox[21 * 4 + 3] = 4.0f32.ln();
                }
                out.push(Tensor::f32(
                    &format!("cls_{stride}"),
                    &[1, n, 1],
                    cls.clone(),
                ));
                out.push(Tensor::f32(&format!("obj_{stride}"), &[1, n, 1], cls));
                out.push(Tensor::f32(&format!("bbox_{stride}"), &[1, n, 4], bbox));
            }
            return Ok(out);
        }
        let mut mesh = vec![0.0f32; 478 * 3];
        let half = 15.0 * self.eye_ratio;
        for (eye, dx) in [
            ([33, 160, 158, 133, 153, 144], 0.0),
            ([362, 385, 387, 263, 373, 380], 100.0),
        ] {
            let points = [
                (0.0, 0.0),
                (10.0, -half),
                (20.0, -half),
                (30.0, 0.0),
                (20.0, half),
                (10.0, half),
            ];
            for (i, (x, y)) in eye.iter().zip(points) {
                mesh[i * 3] = x + dx;
                mesh[i * 3 + 1] = y;
            }
        }
        Ok(vec![
            Tensor::f32("Identity", &[1, 1, 1, 1434], mesh),
            Tensor::f32("Identity_1", &[1, 1, 1, 1], vec![self.presence]),
        ])
    }
}

#[derive(Debug)]
struct Engine(Scripted);

impl InferenceEngine for Engine {
    fn available(&self) -> Vec<Provider> {
        vec![Provider::Cpu]
    }

    fn load(
        &self,
        _: ModelSource<'_>,
        _: ProviderChoice,
    ) -> Result<Box<dyn Model>, InferenceError> {
        Ok(Box::new(self.0))
    }

    fn probe(&self, _: ProviderChoice) -> Result<Probe, InferenceError> {
        unreachable!()
    }
}

fn analyze(scripted: Scripted) -> (Vec<FaceView>, bool) {
    let store = Arc::new(MemoryModelStore::default());
    let models = Arc::new(ModelService::new(
        catalog(),
        store.clone(),
        Arc::new(NoEvents),
    ));
    let analyzer = FaceAnalyzer::new(
        models,
        Arc::new(Engine(scripted)),
        Arc::new(MemorySettings::default()),
    );
    let ready_before = analyzer.ready();
    let spec = catalog().into_iter().find(|m| m.id == FACES).unwrap();
    store.install(&spec, &[]);
    assert!(analyzer.ready());
    let photo = Photo {
        id: PhotoId(1),
        metadata: Default::default(),
        assets: PhotoAssets::new(vec![Asset {
            format: MediaFormat::Jpeg,
            path: "a.jpg".into(),
            size: 1,
            hash: crate::testing::fake_hash(b"a"),
        }])
        .unwrap(),
    };
    let image = RgbImage::filled(640, 640, [120, 110, 100]);
    let result = analyzer
        .analyze(&AnalysisInput {
            photo: &photo,
            image: &image,
        })
        .unwrap();
    (faces(&result).unwrap(), ready_before)
}

#[test]
fn finds_faces_and_closed_eyes() {
    let (faces, ready_before) = analyze(Scripted {
        eye_ratio: 0.08,
        ..PERSON
    });
    assert!(!ready_before, "not ready before the models are downloaded");
    assert_eq!(faces.len(), 1);
    let face = faces[0];
    // Centre at cell (1, 1) × 32 = 32 px, 128 px box: −32 to 96 px,
    // clipped to the 640-pixel image.
    assert!((face.x - 0.0).abs() < 1e-6, "{face:?}");
    assert!((face.width - 96.0 / 640.0).abs() < 1e-6, "{face:?}");
    assert_eq!(face.eyes_closed, Some(true));
    assert!((face.eye_openness.unwrap() - 0.08).abs() < 1e-4);
    assert!((0.0..=1.0).contains(&face.sharpness));
}

#[test]
fn the_signal_looks_at_important_faces() {
    let face = |size: f32, eyes_closed, sharpness| FaceView {
        x: 0.0,
        y: 0.0,
        width: size,
        height: size,
        score: 0.9,
        eyes_closed,
        eye_openness: None,
        yaw: None,
        sharpness,
    };
    assert_eq!(signal(&[]), None);
    // A small face in the background blinking does not count.
    let s = signal(&[face(0.4, Some(false), 0.8), face(0.1, Some(true), 0.2)]).unwrap();
    assert_eq!(s.eyes_closed(), Some(false));
    assert_eq!(s.sharpness, 0.8);
    // Two people of similar size: one blink counts.
    let s = signal(&[face(0.4, Some(false), 0.8), face(0.35, Some(true), 0.9)]).unwrap();
    assert_eq!(s.eyes_closed(), Some(true));
    assert_eq!((s.judged, s.blinking), (2, 1));
    assert_eq!(signal(&[face(0.4, None, 0.5)]).unwrap().eyes_closed(), None);
    // A group: unjudged and background faces are not counted.
    let s = signal(&[
        face(0.3, Some(true), 0.8),
        face(0.3, Some(true), 0.8),
        face(0.28, Some(false), 0.8),
        face(0.3, None, 0.8),
        face(0.05, Some(true), 0.8),
    ])
    .unwrap();
    assert_eq!((s.judged, s.blinking), (3, 2));
}

#[test]
fn open_eyes_are_open() {
    let (faces, _) = analyze(PERSON);
    assert_eq!(faces[0].eyes_closed, Some(false));
}

#[test]
fn drops_faces_the_mesh_does_not_confirm() {
    // An animal face: a hesitant detection the mesh does not see as a face.
    let (faces, _) = analyze(Scripted {
        score: 0.8,
        presence: 3.0,
        ..PERSON
    });
    assert!(faces.is_empty(), "{faces:?}");
    // A sure detection stays, without the mesh's readings.
    let (faces, _) = analyze(Scripted {
        score: 0.95,
        presence: 3.0,
        ..PERSON
    });
    assert_eq!(faces.len(), 1);
    assert_eq!((faces[0].eyes_closed, faces[0].yaw), (None, None));
}
