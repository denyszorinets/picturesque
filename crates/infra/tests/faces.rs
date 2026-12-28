//! Faces and closed eyes on real photos with the real models.
//!
//! Needs the YuNet detector and the face mesh (see `models::catalog`):
//!
//!     PICTURESQUE_FACE_DETECTOR=/path/face_detection_yunet_2023mar.onnx \
//!     PICTURESQUE_FACE_MESH=/path/mesh.onnx \
//!     PICTURESQUE_FACE_ID=/path/face_recognition_sface_2021dec.onnx \
//!     PICTURESQUE_EYE_STATE=/path/ocec_l.onnx \
//!     cargo test -p picturesque-infra --test faces -- --ignored

use std::path::{Path, PathBuf};
use std::sync::Arc;

use picturesque_app::analysis::faces::{FaceAnalyzer, signatures};
use picturesque_app::api::{Api, AppContext};
use picturesque_app::models::{
    EYE_STATE_FILE, FACE_DETECTOR_FILE, FACE_ID_FILE, FACE_MESH_FILE, FACES,
};
use picturesque_app::ports::catalog::PhotoCatalog;
use picturesque_app::ports::events::NoEvents;
use picturesque_app::ports::inference::{InferenceEngine, ModelSource, ProviderChoice, Tensor};
use picturesque_app::ports::models::{ModelFile, ModelSpec};
use picturesque_app::ports::settings::SettingsStore;
use picturesque_app::settings::Settings;
use picturesque_core::eyes::{EYE_HEIGHT, EYE_WIDTH};
use picturesque_core::hash::ContentHash;
use picturesque_core::media::MediaFormat;
use picturesque_core::people::{Grade, People};
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets, PhotoId};
use picturesque_core::series::{SAME_PERSON, face_similarity};
use picturesque_infra::catalog::SqliteCatalog;
use picturesque_infra::fs::StdFileSystem;
use picturesque_infra::geocode::GeoNamesGeocoder;
use picturesque_infra::images::{VipsDecoder, VipsPixels};
use picturesque_infra::metadata::ExifMetadataReader;
use serde_json::{Value, json};

fn spec(models: &Path, files: &[(&str, PathBuf)]) -> ModelSpec {
    ModelSpec {
        id: FACES.into(),
        name: FACES.into(),
        purpose: String::new(),
        version: 1,
        license: "MIT".into(),
        license_url: String::new(),
        homepage: String::new(),
        files: files
            .iter()
            .map(|(name, source)| {
                let dest = models.join(FACES).join("v1").join(name);
                std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
                std::fs::copy(source, &dest).unwrap();
                ModelFile {
                    name: (*name).into(),
                    url: "http://127.0.0.1:9/unused".into(),
                    sha256: String::new(),
                    size: std::fs::metadata(source).unwrap().len(),
                }
            })
            .collect(),
    }
}

/// The eye classifier takes a batch of both eyes at the size `core::eyes`
/// crops them, and answers one probability per eye. Guards the fallback to
/// the eye aspect ratio from hiding a mismatch.
#[test]
#[ignore = "needs the eye classifier (PICTURESQUE_EYE_STATE)"]
fn eye_classifier_takes_two_eye_crops() {
    let path =
        PathBuf::from(std::env::var_os("PICTURESQUE_EYE_STATE").expect("PICTURESQUE_EYE_STATE"));
    let engine = picturesque_infra::inference::OrtEngine::new(1);
    let model = engine
        .load(ModelSource::File(&path), ProviderChoice::Cpu)
        .unwrap();
    let (h, w) = (EYE_HEIGHT as usize, EYE_WIDTH as usize);
    let outputs = model
        .run(vec![Tensor::f32(
            "images",
            &[2, 3, h, w],
            vec![0.5; 2 * 3 * h * w],
        )])
        .unwrap();
    let open = outputs[0].as_f32().unwrap();
    assert_eq!(open.len(), 2, "{open:?}");
    assert!(open.iter().all(|p| (0.0..=1.0).contains(p)), "{open:?}");
}

#[test]
#[ignore = "needs the face models (PICTURESQUE_FACE_DETECTOR, PICTURESQUE_FACE_MESH, PICTURESQUE_FACE_ID, PICTURESQUE_EYE_STATE)"]
fn closed_eye_fixtures_are_detected() {
    let var = |name: &str| PathBuf::from(std::env::var_os(name).expect(name));
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("Clean");
    std::fs::create_dir_all(&lib).unwrap();
    let models = dir.path().join("models");
    let spec = spec(
        &models,
        &[
            (FACE_DETECTOR_FILE, var("PICTURESQUE_FACE_DETECTOR")),
            (FACE_MESH_FILE, var("PICTURESQUE_FACE_MESH")),
            (FACE_ID_FILE, var("PICTURESQUE_FACE_ID")),
            (EYE_STATE_FILE, var("PICTURESQUE_EYE_STATE")),
        ],
    );
    let catalog = Arc::new(SqliteCatalog::open_in_memory().unwrap());
    catalog
        .save_settings(&Settings {
            library_root: Some(lib.clone()),
            ..Default::default()
        })
        .unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/faces");
    let mut photos: Vec<(String, PhotoId)> = Vec::new();
    for (n, name) in [
        "closed_stdenis",
        "closed_veronez",
        "open_bennekom",
        "open_bruhl",
    ]
    .iter()
    .enumerate()
    {
        let file = format!("{name}.jpg");
        std::fs::copy(fixtures.join(&file), lib.join(&file)).unwrap();
        let id = catalog
            .insert_photo(&NewPhoto {
                metadata: Default::default(),
                assets: PhotoAssets::new(vec![Asset {
                    format: MediaFormat::Jpeg,
                    path: file.clone().into(),
                    size: std::fs::metadata(lib.join(&file)).unwrap().len(),
                    hash: ContentHash::from_bytes([n as u8 + 1; 32]),
                }])
                .unwrap(),
            })
            .unwrap();
        photos.push(((*name).to_owned(), id));
    }
    let api = Api::new(AppContext {
        people_store: catalog.clone(),
        pipeline_store: catalog.clone(),
        watcher: Arc::new(picturesque_app::ports::watcher::NoWatcher),
        critic: Arc::new(picturesque_infra::critic::CriticAdapter::new()),
        power: Arc::new(picturesque_infra::power::SystemPower),
        settings_store: catalog.clone(),
        catalog: catalog.clone(),
        fs: Arc::new(StdFileSystem),
        metadata: Arc::new(ExifMetadataReader),
        geocoder: Arc::new(GeoNamesGeocoder::default()),
        events: Arc::new(NoEvents),
        decoder: Arc::new(VipsDecoder),
        sidecars: Arc::new(picturesque_infra::xmp::XmpSidecars),
        pixels: Arc::new(VipsPixels),
        analyzers: Vec::new(),
        inference: Arc::new(picturesque_infra::inference::OrtEngine::new(4)),
        models: vec![spec],
        model_store: Arc::new(picturesque_infra::models::HttpModelStore::new(models)),
        cache_dir: dir.path().join("cache"),
    })
    .unwrap();

    assert_eq!(api.run_analysis(), 4);
    let ids: Vec<(String, PhotoId)> = photos.clone();
    for (name, id) in photos {
        let faces: Value =
            api.call("get_photo", json!({ "photo_id": id.0 })).unwrap()["faces"].clone();
        let faces = faces
            .as_array()
            .unwrap_or_else(|| panic!("{name}: {faces}"));
        assert!(!faces.is_empty(), "{name}: no face");
        let closed: Vec<&Value> = faces.iter().map(|f| &f["eyes_closed"]).collect();
        if name.starts_with("closed") {
            assert_eq!(closed[0], &json!(true), "{name}: {faces:?}");
        } else {
            assert!(
                closed.iter().all(|c| **c == json!(false)),
                "{name}: {faces:?}"
            );
        }
        for f in faces {
            assert!((0.0..=1.0).contains(&f["sharpness"].as_f64().unwrap()));
        }
    }

    // Four different people: each face has a signature, and none looks like
    // another's.
    let results = catalog.analysis_results(FaceAnalyzer::ID).unwrap();
    let mut mains: Vec<(String, Vec<f32>)> = Vec::new();
    for (name, id) in &ids {
        let result = &results.iter().find(|(p, _)| p == id).unwrap().1;
        let sig = signatures(result)
            .into_iter()
            .next()
            .flatten()
            .unwrap_or_else(|| panic!("{name}: no signature in {result}"));
        assert_eq!(sig.len(), 128, "{name}");
        mains.push((name.clone(), sig));
    }
    for (i, (a_name, a)) in mains.iter().enumerate() {
        assert!(face_similarity(a, a).unwrap() > 0.999);
        for (b_name, b) in &mains[i + 1..] {
            let s = face_similarity(a, b).unwrap();
            println!("{a_name} vs {b_name}: {s:.3}");
            assert!(s < SAME_PERSON, "{a_name} vs {b_name}: {s}");
        }
    }
    // Grouped library-wide, the four faces are four people.
    let mut people = People::default();
    let grouped: Vec<_> = mains
        .iter()
        .map(|(_, s)| people.assign(s, Grade::Seed))
        .collect();
    assert_eq!(people.len(), 4, "{grouped:?}");
}
