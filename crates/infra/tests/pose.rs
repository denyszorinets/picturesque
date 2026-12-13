//! Body pose on real photos with the real RTMO model.
//!
//! Needs the model (see `models::catalog`):
//!
//!     PICTURESQUE_POSE_MODEL=/path/model.onnx \
//!     cargo test -p picturesque-infra --test pose -- --ignored

use std::path::{Path, PathBuf};
use std::sync::Arc;

use picturesque_app::analysis::pose::{PoseAnalyzer, main_of};
use picturesque_app::api::{Api, AppContext};
use picturesque_app::models::{POSE, POSE_FILE};
use picturesque_app::ports::catalog::PhotoCatalog;
use picturesque_app::ports::events::NoEvents;
use picturesque_app::ports::models::{ModelFile, ModelSpec};
use picturesque_app::ports::settings::SettingsStore;
use picturesque_app::settings::Settings;
use picturesque_core::hash::ContentHash;
use picturesque_core::media::MediaFormat;
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets, PhotoId};
use picturesque_infra::catalog::SqliteCatalog;
use picturesque_infra::fs::StdFileSystem;
use picturesque_infra::geocode::GeoNamesGeocoder;
use picturesque_infra::images::{VipsDecoder, VipsPixels};
use picturesque_infra::metadata::ExifMetadataReader;

#[test]
#[ignore = "needs the pose model (PICTURESQUE_POSE_MODEL)"]
fn people_and_their_poses_are_found_on_real_photos() {
    let model = PathBuf::from(std::env::var_os("PICTURESQUE_POSE_MODEL").expect("model path"));
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("Clean");
    std::fs::create_dir_all(&lib).unwrap();
    let models = dir.path().join("models");
    let dest = models.join(POSE).join("v1").join(POSE_FILE);
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::copy(&model, &dest).unwrap();
    let spec = ModelSpec {
        id: POSE.into(),
        name: POSE.into(),
        purpose: String::new(),
        version: 1,
        license: "Apache-2.0".into(),
        license_url: String::new(),
        homepage: String::new(),
        files: vec![ModelFile {
            name: POSE_FILE.into(),
            url: "http://127.0.0.1:9/unused".into(),
            sha256: String::new(),
            size: std::fs::metadata(&model).unwrap().len(),
        }],
    };

    let catalog = Arc::new(SqliteCatalog::open_in_memory().unwrap());
    catalog
        .save_settings(&Settings {
            library_root: Some(lib.clone()),
            ..Default::default()
        })
        .unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pose");
    let mut photos: Vec<(&str, PhotoId)> = Vec::new();
    for (n, name) in ["natarajasana", "odissi"].into_iter().enumerate() {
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
        photos.push((name, id));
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

    assert_eq!(api.run_analysis(), 2);
    let results = catalog.analysis_results(PoseAnalyzer::ID).unwrap();
    let mut signatures = Vec::new();
    for (name, id) in &photos {
        let result = &results
            .iter()
            .find(|(p, _)| p == id)
            .unwrap_or_else(|| panic!("{name}: no result"))
            .1;
        let main = main_of(result).unwrap_or_else(|| panic!("{name}: no main person: {result}"));
        println!("{name}: score {:.2}, area {:.2}", main.score, main.area);
        assert!(main.score >= 0.5, "{name}: {main:?}");
        // One person who fills a good part of the frame.
        assert!(main.area > 0.1, "{name}: {main:?}");
        let sig = main
            .signature()
            .unwrap_or_else(|| panic!("{name}: no pose"));
        println!("{name}: {:?}", sig.angles);
        signatures.push(sig);
    }
    // The same pose is close to itself; two different poses are far apart.
    assert_eq!(signatures[0].distance(&signatures[0]), Some(0.0));
    let apart = signatures[0].distance(&signatures[1]);
    println!("distance between the poses: {apart:?}");
    assert!(
        apart.is_some_and(
            |d| d > picturesque_core::series::HierarchySettings::default().pose_max_deg
        ),
        "{apart:?}"
    );
}
