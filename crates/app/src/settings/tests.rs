use std::sync::Mutex;

use super::*;
use crate::testing::{MemFs, MemoryCatalog};

/// Settings kept in memory.
#[derive(Default)]
pub struct MemorySettings(pub Mutex<Option<Settings>>);

impl SettingsStore for MemorySettings {
    fn load_settings(&self) -> Result<Settings, CatalogError> {
        Ok(self.0.lock().unwrap().clone().unwrap_or_default())
    }

    fn save_settings(&self, settings: &Settings) -> Result<(), CatalogError> {
        *self.0.lock().unwrap() = Some(settings.clone());
        Ok(())
    }
}

fn abs(p: &str) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(format!("C:\\{p}"))
    } else {
        PathBuf::from(format!("/{p}"))
    }
}

fn service(writable: &[&str]) -> (SettingsService, Arc<MemorySettings>) {
    let store = Arc::new(MemorySettings::default());
    let fs = writable
        .iter()
        .fold(MemFs::new(), |fs, p| fs.dir(abs(p).to_str().unwrap()));
    (
        SettingsService::new(
            store.clone(),
            Arc::new(fs),
            Arc::new(MemoryCatalog::default()),
        ),
        store,
    )
}

#[test]
fn defaults_when_nothing_is_saved() {
    let (service, _) = service(&[]);

    assert_eq!(service.get().unwrap(), Settings::default());
    assert_eq!(service.get().unwrap().path_template, DEFAULT_PATH_TEMPLATE);
}

#[test]
fn saves_a_valid_library_root() {
    let (service, store) = service(&["photos"]);

    let settings = service
        .update(SettingsUpdate {
            library_root: Some(abs("photos")),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(settings.library_root, Some(abs("photos")));
    assert_eq!(store.load_settings().unwrap(), settings);
}

#[test]
fn rejects_a_relative_library_root() {
    let (service, _) = service(&[]);

    let err = service
        .update(SettingsUpdate {
            library_root: Some("photos".into()),
            ..Default::default()
        })
        .unwrap_err();

    assert!(
        matches!(&err, SettingsError::Invalid(m) if m.contains("absolute")),
        "{err}"
    );
}

#[test]
fn rejects_an_unusable_library_root_with_the_reason() {
    let (service, _) = service(&[]);

    let err = service
        .update(SettingsUpdate {
            library_root: Some(abs("missing")),
            ..Default::default()
        })
        .unwrap_err();

    assert!(
        matches!(&err, SettingsError::Invalid(m) if m.contains("does not exist")),
        "{err}"
    );
}

#[test]
fn rejects_a_read_only_library_root() {
    let store = Arc::new(MemorySettings::default());
    let fs = MemFs::new()
        .dir(abs("ro").to_str().unwrap())
        .read_only(abs("ro").to_str().unwrap());
    let service = SettingsService::new(store, Arc::new(fs), Arc::new(MemoryCatalog::default()));

    let err = service
        .update(SettingsUpdate {
            library_root: Some(abs("ro")),
            ..Default::default()
        })
        .unwrap_err();

    assert!(
        matches!(&err, SettingsError::Invalid(m) if m.contains("not writable")),
        "{err}"
    );
}

#[test]
fn the_library_folder_cannot_change_once_it_has_photos() {
    use picturesque_core::hash::ContentHash;
    use picturesque_core::media::MediaFormat;
    use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets};

    let store = Arc::new(MemorySettings::default());
    let fs = MemFs::new()
        .dir(abs("a").to_str().unwrap())
        .dir(abs("b").to_str().unwrap());
    let catalog = Arc::new(MemoryCatalog::default());
    let service = SettingsService::new(store, Arc::new(fs), catalog.clone());
    service
        .update(SettingsUpdate {
            library_root: Some(abs("a")),
            ..Default::default()
        })
        .unwrap();
    // While empty, it can still change.
    service
        .update(SettingsUpdate {
            library_root: Some(abs("b")),
            ..Default::default()
        })
        .unwrap();
    catalog
        .insert_photo(&NewPhoto {
            metadata: Default::default(),
            assets: PhotoAssets::new(vec![Asset {
                format: MediaFormat::Jpeg,
                path: "x.jpg".into(),
                size: 1,
                hash: ContentHash::from_bytes([1; 32]),
            }])
            .unwrap(),
        })
        .unwrap();

    let err = service
        .update(SettingsUpdate {
            library_root: Some(abs("a")),
            ..Default::default()
        })
        .unwrap_err();
    assert!(
        matches!(&err, SettingsError::Invalid(m) if m.contains("1 photos")),
        "{err}"
    );
    // Saving the same folder again is fine.
    assert!(
        service
            .update(SettingsUpdate {
                library_root: Some(abs("b")),
                ..Default::default()
            })
            .is_ok()
    );
}

#[test]
fn invalid_update_saves_nothing() {
    let (service, store) = service(&["photos"]);

    let result = service.update(SettingsUpdate {
        library_root: Some(abs("photos")),
        path_template: Some("   ".into()),
        ..Default::default()
    });

    assert!(result.is_err());
    assert_eq!(store.load_settings().unwrap(), Settings::default());
}

#[test]
fn updates_only_the_given_fields() {
    let (service, _) = service(&["photos"]);
    service
        .update(SettingsUpdate {
            library_root: Some(abs("photos")),
            ..Default::default()
        })
        .unwrap();

    let settings = service
        .update(SettingsUpdate {
            path_template: Some(" {year}/{name}.{ext} ".into()),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(settings.library_root, Some(abs("photos")));
    assert_eq!(settings.path_template, "{year}/{name}.{ext}");
}

#[test]
fn rejects_an_invalid_template_with_the_parser_message() {
    let (service, _) = service(&[]);

    let err = service
        .update(SettingsUpdate {
            path_template: Some("{year}/{name}".into()),
            ..Default::default()
        })
        .unwrap_err();

    assert!(
        matches!(&err, SettingsError::Invalid(m) if m.contains(".{ext}")),
        "{err}"
    );
}

#[test]
fn the_personal_weight_is_a_share() {
    let (service, _) = service(&[]);
    let update = |personal_weight| {
        service.update(SettingsUpdate {
            taste: Some(TasteSettings {
                personal_weight,
                ..Default::default()
            }),
            ..Default::default()
        })
    };

    assert_eq!(update(1.0).unwrap().taste.personal_weight, 1.0);
    let err = update(1.5).unwrap_err();
    assert!(
        matches!(&err, SettingsError::Invalid(m) if m.contains("150%")),
        "{err}"
    );
}

#[test]
fn critic_settings_are_validated() {
    let (service, _) = service(&[]);
    let update = |critic: CriticSettings| {
        service.update(SettingsUpdate {
            critic: Some(critic),
            ..Default::default()
        })
    };
    let ok = CriticSettings {
        enabled: true,
        rubric: Some("Light only.".into()),
        ..Default::default()
    };
    assert_eq!(update(ok.clone()).unwrap().critic.rubric(), "Light only.");
    for (bad, message) in [
        (
            CriticSettings {
                server: "ftp://host".into(),
                ..ok.clone()
            },
            "http://",
        ),
        (
            CriticSettings {
                model: " ".into(),
                ..ok.clone()
            },
            "Choose a model",
        ),
        (
            CriticSettings {
                rubric: Some("x".repeat(CriticSettings::MAX_RUBRIC + 1)),
                ..ok.clone()
            },
            "too long",
        ),
    ] {
        let err = update(bad).unwrap_err();
        assert!(
            matches!(&err, SettingsError::Invalid(m) if m.contains(message)),
            "{err}"
        );
    }
    let err = update(CriticSettings {
        score_weight: 2.0,
        ..ok.clone()
    })
    .unwrap_err();
    assert!(
        matches!(&err, SettingsError::Invalid(m) if m.contains("200%")),
        "{err}"
    );
    for (weight, valid) in [(-0.1, false), (1.5, false), (0.0, true), (1.0, true)] {
        let result = update(CriticSettings {
            potential_weight: weight,
            ..ok.clone()
        });
        assert_eq!(result.is_ok(), valid, "potential_weight {weight}");
    }
    // An empty rubric means the default one.
    let blank = CriticSettings {
        rubric: Some("  ".into()),
        ..ok
    };
    assert_eq!(blank.rubric(), crate::critic::DEFAULT_RUBRIC);
}

#[test]
fn the_critic_preset_defaults_to_professional_and_round_trips() {
    // Settings saved before presets existed.
    let old: CriticSettings =
        serde_json::from_str(r#"{"enabled": true, "rubric": "Light only."}"#).unwrap();
    assert_eq!(old.preset, CriticPreset::Professional);
    assert_eq!(CriticSettings::default().preset, CriticPreset::Professional);
    // (JSON, preset)
    let cases = [
        ("professional", CriticPreset::Professional),
        ("amateur", CriticPreset::Amateur),
        ("beginner", CriticPreset::Beginner),
    ];
    for (name, preset) in cases {
        let c: CriticSettings =
            serde_json::from_str(&format!(r#"{{"preset": "{name}"}}"#)).unwrap();
        assert_eq!(c.preset, preset);
        assert_eq!(serde_json::to_value(&c).unwrap()["preset"], name);
    }
    // The custom rubric is independent of the preset.
    let (service, _) = service(&[]);
    let saved = service
        .update(SettingsUpdate {
            critic: Some(CriticSettings {
                preset: CriticPreset::Beginner,
                rubric: Some("Light only.".into()),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(saved.critic.preset, CriticPreset::Beginner);
    assert_eq!(saved.critic.rubric(), "Light only.");
}

#[test]
fn default_template_is_valid() {
    assert!(PathTemplate::parse(DEFAULT_PATH_TEMPLATE).is_ok());
}

#[test]
fn stored_settings_missing_fields_take_defaults() {
    let settings: Settings = serde_json::from_str("{}").unwrap();

    assert_eq!(settings, Settings::default());
}

#[test]
fn saves_valid_series_thresholds_and_rejects_others() {
    let (service, store) = service(&[]);
    let series = SeriesSettings {
        max_gap_seconds: 90,
        max_distance: 12,
        ..Default::default()
    };

    let saved = service
        .update(SettingsUpdate {
            series: Some(series),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(saved.series, series);
    assert_eq!(
        store
            .load_settings()
            .unwrap()
            .series
            .thresholds()
            .max_gap_seconds,
        90
    );

    for bad in [
        SeriesSettings {
            max_gap_seconds: 0,
            max_distance: 10,
            ..Default::default()
        },
        SeriesSettings {
            max_gap_seconds: 3601,
            max_distance: 10,
            ..Default::default()
        },
        SeriesSettings {
            max_gap_seconds: 30,
            max_distance: 33,
            ..Default::default()
        },
    ] {
        let err = service
            .update(SettingsUpdate {
                series: Some(bad),
                ..Default::default()
            })
            .unwrap_err();
        assert!(matches!(err, SettingsError::Invalid(_)), "{bad:?}");
    }
    assert_eq!(store.load_settings().unwrap().series, series);
}

#[test]
fn partial_series_settings_take_defaults() {
    let settings: Settings = serde_json::from_str(r#"{"series": {"max_gap_seconds": 5}}"#).unwrap();
    assert_eq!(settings.series.max_gap_seconds, 5);
    assert_eq!(
        settings.series.max_distance,
        SeriesSettings::default().max_distance
    );
}

#[test]
fn rescan_interval_is_validated() {
    let (service, _) = service(&[]);
    assert_eq!(service.get().unwrap().import.rescan_minutes, 5);
    for (minutes, ok) in [(0, true), (1440, true), (1441, false)] {
        let result = service.update(SettingsUpdate {
            import: Some(ImportSettings {
                rescan_minutes: minutes,
            }),
            ..Default::default()
        });
        assert_eq!(result.is_ok(), ok, "{minutes}");
    }
    assert_eq!(service.get().unwrap().import.rescan_minutes, 1440);
}

#[test]
fn remembers_that_the_culling_tour_was_seen() {
    let (service, _) = service(&[]);
    assert!(!service.get().unwrap().onboarding.tour_done);

    let saved = service
        .update(SettingsUpdate {
            onboarding: Some(OnboardingSettings { tour_done: true }),
            ..Default::default()
        })
        .unwrap();
    assert!(saved.onboarding.tour_done);
    assert!(service.get().unwrap().onboarding.tour_done);
}
