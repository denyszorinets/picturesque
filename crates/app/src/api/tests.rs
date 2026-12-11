use serde_json::json;

use super::*;
use crate::testing::{FakeMetadata, MemFs, TestWorld};

fn api() -> Api {
    Api::new(TestWorld::new(MemFs::new(), FakeMetadata::default()).context()).unwrap()
}

#[test]
fn app_info_returns_name_and_version() {
    let result = api()
        .call("app_info", Value::Null)
        .expect("app_info succeeds");

    assert_eq!(
        result,
        json!({ "name": "Picturesque", "version": env!("CARGO_PKG_VERSION") })
    );
}

#[test]
fn app_info_accepts_empty_object_arguments() {
    assert!(api().call("app_info", json!({})).is_ok());
}

#[test]
fn app_info_rejects_arguments() {
    let err = api()
        .call("app_info", json!({ "unexpected": 1 }))
        .expect_err("arguments are rejected");

    assert_eq!(err.code, ApiErrorCode::InvalidArguments);
}

#[test]
fn every_listed_command_is_dispatched_once() {
    let groups = [
        general::COMMANDS,
        library::COMMANDS,
        import::COMMANDS,
        output::COMMANDS,
        ai::COMMANDS,
    ];
    let mut all: Vec<&str> = groups.concat();
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count, "a command is listed in two groups");
    let api = api();
    for command in all {
        // Arguments no command accepts: each must be reached and reject them
        // (or ignore them), never fall through as unknown.
        if let Err(e) = api.call(command, json!(["not", "arguments"])) {
            assert_ne!(e.code, ApiErrorCode::UnknownCommand, "{command}");
        }
    }
}

#[test]
fn unknown_command_is_reported() {
    let err = api()
        .call("does_not_exist", Value::Null)
        .expect_err("unknown command fails");

    assert_eq!(err.code, ApiErrorCode::UnknownCommand);
    assert!(err.message.contains("does_not_exist"));
}

#[test]
fn errors_serialize_with_snake_case_codes() {
    let err = ApiError::new(ApiErrorCode::InvalidArguments, "bad");

    assert_eq!(
        serde_json::to_value(err).expect("serializes"),
        json!({ "code": "invalid_arguments", "message": "bad" })
    );
}

#[test]
fn get_settings_returns_defaults() {
    let result = api().call("get_settings", Value::Null).unwrap();

    assert_eq!(
        result,
        json!({
            "library_root": null,
            "path_template": crate::settings::DEFAULT_PATH_TEMPLATE,
            "sidecar_naming": "file_extension",
            "series": {
                "max_gap_seconds": 30,
                "max_distance": 16,
                "group_gap_seconds": 600,
                "gps_jump_m": 200,
                "pose_max_deg": 25,
                "view_max_yaw_deg": 30,
            },
            "ranking": { "sharpness": 0.6, "exposure": 0.3, "noise": 0.1, "aesthetic": 0.4 },
            "ai": { "provider": "auto", "pose": true },
            "import": { "rescan_minutes": 5 },
            "auto_pick": { "enabled": true, "min_quality": 0.5, "suggest_rejects": true },
            "taste": { "personal_weight": 0.5, "shared": true },
            "critic": {
                "enabled": false,
                "backend": "builtin",
                "server": "http://127.0.0.1:11434/v1",
                "model": "qwen3-vl:4b",
                "preset": "professional",
                "rubric": null,
                "background": false,
                "intensity": "gentle",
                "score_weight": 0.25,
                "potential_weight": 0.15
            },
            "onboarding": { "tour_done": false },
            "open_folder": null,
            "recent_folders": [],
            "labels": { "pick": "green", "auto_pick": "yellow" },
            "delete_after_copy": "verified",
            "delete_after_import": "never",
            "pair_view": "image"
        })
    );
}

#[test]
fn update_settings_applies_and_returns_settings() {
    let api = api();

    let result = api
        .call(
            "update_settings",
            json!({ "path_template": "{year}/{name}.{ext}" }),
        )
        .unwrap();

    assert_eq!(result["path_template"], "{year}/{name}.{ext}");
    assert_eq!(api.call("get_settings", Value::Null).unwrap(), result);
}

#[test]
fn invalid_settings_are_invalid_arguments() {
    let err = api()
        .call(
            "update_settings",
            json!({ "library_root": "relative/path" }),
        )
        .unwrap_err();

    assert_eq!(err.code, ApiErrorCode::InvalidArguments);
    assert!(err.message.contains("absolute"));
}

#[test]
fn taste_status_starts_with_nothing_learned() {
    let status = api().call("taste_status", Value::Null).unwrap();
    assert_eq!(
        status,
        json!({ "picks": 0, "rejects": 0, "needed": 10, "learned": false, "agreement": null })
    );
}

#[test]
fn ai_status_follows_the_provider_setting() {
    let api = api();
    let status = api.call("ai_status", Value::Null).unwrap();
    assert_eq!(status["choice"], "auto");
    assert_eq!(status["provider"], "cpu");
    assert_eq!(status["available"], json!(["cpu"]));

    let settings = api
        .call("update_settings", json!({ "ai": { "provider": "webgpu" } }))
        .unwrap();
    assert_eq!(settings["ai"]["provider"], "webgpu");
    let status = api.call("ai_status", Value::Null).unwrap();
    assert_eq!(status["choice"], "webgpu");
    assert_eq!(status["provider"], "cpu");
    assert!(status["problem"].as_str().unwrap().contains("WebGPU"));

    let err = api
        .call("update_settings", json!({ "ai": { "provider": "tpu" } }))
        .unwrap_err();
    assert_eq!(err.code, ApiErrorCode::InvalidArguments);
}

#[test]
fn an_unknown_critic_preset_is_rejected_and_settings_stay_unchanged() {
    let api = api();
    let before = api.call("get_settings", json!({})).unwrap();

    let err = api
        .call(
            "update_settings",
            json!({ "critic": { "preset": "custom" } }),
        )
        .unwrap_err();

    assert_eq!(err.code, ApiErrorCode::InvalidArguments);
    assert_eq!(api.call("get_settings", json!({})).unwrap(), before);
}

#[test]
fn unknown_settings_fields_are_rejected() {
    let err = api()
        .call("update_settings", json!({ "colour": "blue" }))
        .unwrap_err();

    assert_eq!(err.code, ApiErrorCode::InvalidArguments);
}

mod decisions {
    use picturesque_core::hash::ContentHash;
    use picturesque_core::media::MediaFormat;
    use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets};
    use serde_json::json;

    use std::path::Path;

    use serde_json::Value;

    use crate::api::{Api, ApiErrorCode};
    use crate::ports::catalog::PhotoCatalog;
    use crate::ports::settings::SettingsStore;
    use crate::testing::{FakeMetadata, MemFs, TestWorld};

    fn api_with_photos(n: u8) -> (Api, TestWorld) {
        let world = TestWorld::new(MemFs::new(), FakeMetadata::default());
        for i in 0..n {
            world
                .catalog
                .insert_photo(&NewPhoto {
                    metadata: Default::default(),
                    assets: PhotoAssets::new(vec![Asset {
                        format: MediaFormat::Jpeg,
                        path: format!("{i}.jpg").into(),
                        size: 1,
                        hash: ContentHash::from_bytes([i; 32]),
                    }])
                    .unwrap(),
                })
                .unwrap();
        }
        (Api::new(world.context()).unwrap(), world)
    }

    #[test]
    fn sets_flags_and_ratings_independently() {
        let (api, _w) = api_with_photos(2);

        api.call(
            "set_decisions",
            json!({ "changes": [{ "photo_id": 1, "rating": 4 }] }),
        )
        .unwrap();
        let result = api
            .call("set_decisions", json!({ "changes": [{ "photo_id": 1, "flag": "pick" }, { "photo_id": 2, "flag": "reject" }] }))
            .unwrap();

        assert_eq!(
            result,
            json!([{ "photo_id": 1, "flag": "pick", "rating": 4 }, { "photo_id": 2, "flag": "reject", "rating": 0 }])
        );
    }

    /// Photos 1 and 2 are suggested keepers; 2 is rejected.
    fn finishing_world() -> (Api, TestWorld) {
        let (api, world) = api_with_photos(3);
        world
            .settings
            .save_settings(&crate::settings::Settings {
                library_root: Some("/lib".into()),
                ..Default::default()
            })
            .unwrap();
        let keeper = |id: i64| crate::ports::catalog::PhotoScore {
            id: picturesque_core::photo::PhotoId(id),
            score: 0.9,
            aesthetic: None,
            critique: None,
            eyes_closed: None,
            faces: 0,
            keeper: true,
            reject: None,
        };
        world
            .catalog
            .replace_scores(&[keeper(1), keeper(2)])
            .unwrap();
        api.call(
            "set_decisions",
            json!({ "changes": [{ "photo_id": 2, "flag": "reject" }] }),
        )
        .unwrap();
        (api, world)
    }

    fn label(world: &TestWorld, file: &str) -> Option<crate::ports::sidecars::ColorLabel> {
        world
            .sidecars
            .1
            .lock()
            .unwrap()
            .get(Path::new(file))
            .copied()
            .flatten()
    }

    #[test]
    fn finishing_labels_auto_picked_photos_and_writes_their_sidecars() {
        let (api, world) = finishing_world();
        assert_eq!(
            api.call("finish_status", Value::Null).unwrap(),
            json!({ "auto_picked": 1, "labels_to_write": 1, "picks": 0, "rejects": 1 })
        );

        let result = api.call("finish_folder", Value::Null).unwrap();

        assert_eq!(result["auto_labeled"], 1);
        assert_eq!(result["failed"], 0);
        assert_eq!(
            label(&world, "/lib/0.jpg.xmp"),
            Some(crate::ports::sidecars::ColorLabel::Yellow)
        );
        assert_eq!(label(&world, "/lib/1.jpg.xmp"), None, "rejected");
        assert_eq!(
            api.call("finish_status", Value::Null).unwrap()["labels_to_write"],
            0
        );
    }

    #[test]
    fn a_decision_after_finishing_replaces_the_auto_label() {
        let (api, world) = finishing_world();
        api.call("finish_folder", Value::Null).unwrap();

        api.call(
            "set_decisions",
            json!({ "changes": [{ "photo_id": 1, "flag": "pick" }] }),
        )
        .unwrap();
        api.flush_sidecars();
        assert_eq!(
            label(&world, "/lib/0.jpg.xmp"),
            Some(crate::ports::sidecars::ColorLabel::Green)
        );

        api.call(
            "set_decisions",
            json!({ "changes": [{ "photo_id": 1, "flag": "reject" }] }),
        )
        .unwrap();
        api.flush_sidecars();
        assert_eq!(label(&world, "/lib/0.jpg.xmp"), None);
    }

    #[test]
    fn a_photo_no_longer_auto_picked_loses_its_label_when_finishing_again() {
        let (api, world) = finishing_world();
        api.call("finish_folder", Value::Null).unwrap();
        world.catalog.replace_scores(&[]).unwrap();

        assert_eq!(
            api.call("finish_status", Value::Null).unwrap()["labels_to_write"],
            1
        );
        api.call("finish_folder", Value::Null).unwrap();

        assert_eq!(label(&world, "/lib/0.jpg.xmp"), None);
    }

    #[test]
    fn deciding_wakes_the_sidecar_writer() {
        let (api, world) = api_with_photos(1);

        api.call(
            "set_decisions",
            json!({ "changes": [{ "photo_id": 1, "flag": "pick" }] }),
        )
        .unwrap();

        let events = world.events.0.lock().unwrap();
        assert!(
            events.iter().any(|e| matches!(
                e,
                crate::ports::events::AppEvent::SidecarProgress(s) if s.pending == 1
            )),
            "a decision reports a pending sidecar"
        );
    }

    #[test]
    fn an_invalid_change_changes_nothing() {
        let (api, world) = api_with_photos(2);

        let bad_rating = api
            .call("set_decisions", json!({ "changes": [{ "photo_id": 1, "flag": "pick" }, { "photo_id": 2, "rating": 9 }] }))
            .unwrap_err();
        let missing = api
            .call("set_decisions", json!({ "changes": [{ "photo_id": 1, "flag": "pick" }, { "photo_id": 99, "flag": "pick" }] }))
            .unwrap_err();

        assert_eq!(bad_rating.code, ApiErrorCode::InvalidArguments);
        assert_eq!(missing.code, ApiErrorCode::NotFound);
        assert_eq!(
            world
                .catalog
                .decision(picturesque_core::photo::PhotoId(1))
                .unwrap(),
            Default::default()
        );
    }
}
