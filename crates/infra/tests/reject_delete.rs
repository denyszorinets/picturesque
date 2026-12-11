//! Deleting rejects for good on the real file system and catalog (ADR-0018).

use std::path::Path;
use std::sync::Arc;

use picturesque_app::api::{Api, AppContext};
use picturesque_app::ports::catalog::PhotoCatalog;
use picturesque_app::ports::events::NoEvents;
use picturesque_app::ports::fs::FileSystem;
use picturesque_app::ports::settings::SettingsStore;
use picturesque_app::settings::Settings;
use picturesque_core::media::MediaFormat;
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets, PhotoId};
use picturesque_infra::catalog::SqliteCatalog;
use picturesque_infra::fs::StdFileSystem;
use picturesque_infra::geocode::GeoNamesGeocoder;
use picturesque_infra::images::{VipsDecoder, VipsPixels};
use picturesque_infra::metadata::ExifMetadataReader;
use serde_json::{Value, json};

fn add(catalog: &SqliteCatalog, lib: &Path, files: &[(&str, MediaFormat)]) -> PhotoId {
    let assets = files
        .iter()
        .map(|(path, format)| {
            let full = lib.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(&full, format!("{path} contents")).unwrap();
            let (hash, size) = StdFileSystem.hash_file(&full).unwrap();
            Asset {
                format: *format,
                path: (*path).into(),
                size,
                hash,
            }
        })
        .collect();
    catalog
        .insert_photo(&NewPhoto {
            metadata: Default::default(),
            assets: PhotoAssets::new(assets).unwrap(),
        })
        .unwrap()
}

fn wait_until_done(api: &Api) -> Value {
    for _ in 0..200 {
        let status = api.call("delete_rejects_status", Value::Null).unwrap();
        if status["state"] != "running" {
            return status;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the deletion did not finish");
}

#[test]
fn deletes_rejects_from_disk_and_catalog_and_remembers_them() {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("Clean");
    std::fs::create_dir_all(&lib).unwrap();
    let catalog = Arc::new(SqliteCatalog::open_in_memory().unwrap());
    catalog
        .save_settings(&Settings {
            library_root: Some(lib.clone()),
            ..Default::default()
        })
        .unwrap();
    let a = add(
        &catalog,
        &lib,
        &[
            ("2026/a.CR3", MediaFormat::Raw),
            ("2026/a.JPG", MediaFormat::Jpeg),
            ("2026/a.CR3.xmp", MediaFormat::Xmp),
        ],
    );
    let b = add(
        &catalog,
        &lib,
        &[("_Rejected/2026/b.JPG", MediaFormat::Jpeg)],
    );
    let c = add(&catalog, &lib, &[("2026/c.JPG", MediaFormat::Jpeg)]);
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
        inference: Arc::new(picturesque_infra::inference::OrtEngine::new(1)),
        models: Vec::new(),
        model_store: Arc::new(picturesque_infra::models::HttpModelStore::new(
            dir.path().join("models"),
        )),
        cache_dir: dir.path().join("cache"),
    })
    .unwrap();
    api.call(
        "set_decisions",
        json!({ "changes": [
            { "photo_id": a.0, "flag": "reject" },
            { "photo_id": b.0, "flag": "reject" },
        ] }),
    )
    .unwrap();

    let plan = api.call("plan_delete_rejects", Value::Null).unwrap();
    assert_eq!(plan["photos"], 2);
    assert_eq!(plan["files"], 4);
    assert_eq!(plan["in_rejected"], 1);
    // A stale confirmation is refused.
    let stale = api.call("delete_rejects", json!({ "expected_photos": 1 }));
    assert!(stale.is_err());
    assert!(lib.join("2026/a.JPG").exists());

    api.call(
        "delete_rejects",
        json!({ "expected_photos": plan["photos"] }),
    )
    .unwrap();
    let status = wait_until_done(&api);

    assert_eq!(status["state"], "completed");
    assert_eq!(
        (status["deleted"].clone(), status["files"].clone()),
        (json!(2), json!(4))
    );
    for gone in [
        "2026/a.CR3",
        "2026/a.JPG",
        "2026/a.CR3.xmp",
        "_Rejected/2026/b.JPG",
    ] {
        assert!(!lib.join(gone).exists(), "{gone}");
    }
    assert!(lib.join("2026/c.JPG").exists());
    assert!(catalog.photo(a).unwrap().is_none());
    assert!(catalog.photo(b).unwrap().is_none());
    assert!(catalog.photo(c).unwrap().is_some());
    // The three media files are remembered, nothing else.
    let after = api.call("plan_delete_rejects", Value::Null).unwrap();
    assert_eq!(
        (after["photos"].clone(), after["remembered"].clone()),
        (json!(0), json!(3))
    );
    assert_eq!(
        catalog.media_sizes().unwrap().len(),
        2,
        "c plus the remembered sizes"
    );

    assert_eq!(
        api.call("forget_deleted_rejects", Value::Null).unwrap(),
        json!(3)
    );
    let forgotten = api.call("plan_delete_rejects", Value::Null).unwrap();
    assert_eq!(forgotten["remembered"], 0);
}
