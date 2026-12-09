use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use picturesque_core::decision::{Decision, Flag, Rating};
use picturesque_core::hash::ContentHash;
use picturesque_core::media::MediaFormat;
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets, PhotoId};

use super::{SidecarService, SidecarStatus, sidecar_path, sidecar_paths};
use crate::ports::catalog::PhotoCatalog;
use crate::ports::events::AppEvent;
use crate::ports::settings::SettingsStore;
use crate::ports::sidecars::{ColorLabel, SidecarStore, SidecarValues};
use crate::settings::tests::MemorySettings;
use crate::settings::{Settings, SidecarNaming};
use crate::testing::{MemoryCatalog, RecordedEvents};

#[derive(Default)]
struct FakeSidecars {
    files: Mutex<HashMap<PathBuf, Decision>>,
    labels: Mutex<HashMap<PathBuf, Option<ColorLabel>>>,
    writes: Mutex<usize>,
    broken: Vec<PathBuf>,
}

impl SidecarStore for FakeSidecars {
    fn read(&self, path: &Path) -> Result<Option<Decision>, String> {
        Ok(self.files.lock().unwrap().get(path).copied())
    }

    fn write(&self, path: &Path, values: SidecarValues) -> Result<(ContentHash, u64), String> {
        let decision = values.decision;
        self.labels
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), values.label);
        if self.broken.iter().any(|b| b == path) {
            return Err("cannot parse existing sidecar".into());
        }
        *self.writes.lock().unwrap() += 1;
        self.files
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), decision);
        Ok((ContentHash::from_bytes([decision.rating.stars(); 32]), 100))
    }
}

fn asset(path: &str, n: u8) -> Asset {
    Asset {
        format: MediaFormat::from_file_name(path).unwrap(),
        path: path.into(),
        size: 1,
        hash: ContentHash::from_bytes([n; 32]),
    }
}

fn d(flag: Flag, stars: u8) -> Decision {
    Decision {
        flag,
        rating: Rating::new(stars).unwrap(),
    }
}

struct World {
    catalog: Arc<MemoryCatalog>,
    store: Arc<FakeSidecars>,
    service: Arc<SidecarService>,
    events: Arc<RecordedEvents>,
    settings: Arc<MemorySettings>,
}

fn world(store: FakeSidecars, naming: SidecarNaming) -> World {
    let catalog = Arc::new(MemoryCatalog::default());
    let settings = Arc::new(MemorySettings::default());
    settings
        .save_settings(&Settings {
            library_root: Some("/lib".into()),
            sidecar_naming: naming,
            ..Default::default()
        })
        .unwrap();
    let store = Arc::new(store);
    let events = Arc::new(RecordedEvents::default());
    let service = Arc::new(SidecarService::new(
        catalog.clone(),
        settings.clone(),
        store.clone(),
        events.clone(),
    ));
    let settings_handle = settings.clone();
    World {
        catalog,
        store,
        service,
        events,
        settings: settings_handle,
    }
}

fn add(catalog: &MemoryCatalog, assets: Vec<Asset>) -> PhotoId {
    catalog
        .insert_photo(&NewPhoto {
            metadata: Default::default(),
            assets: PhotoAssets::new(assets).unwrap(),
        })
        .unwrap()
}

#[test]
fn names_new_sidecars_after_the_primary_file() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let pair = add(
        &w.catalog,
        vec![asset("2026/IMG_1.CR3", 1), asset("2026/IMG_1.JPG", 2)],
    );
    let photo = w.catalog.photo(pair).unwrap().unwrap();

    assert_eq!(
        sidecar_path(&photo, SidecarNaming::FileExtension),
        Path::new("2026/IMG_1.CR3.xmp")
    );
    assert_eq!(
        sidecar_path(&photo, SidecarNaming::BaseName),
        Path::new("2026/IMG_1.xmp")
    );
}

#[test]
fn existing_sidecars_are_updated_in_place() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let id = add(
        &w.catalog,
        vec![asset("2026/IMG_1.CR3", 1), asset("2026/IMG_1.xmp", 3)],
    );
    let photo = w.catalog.photo(id).unwrap().unwrap();

    assert_eq!(
        sidecar_path(&photo, SidecarNaming::FileExtension),
        Path::new("2026/IMG_1.xmp")
    );
}

#[test]
fn flush_writes_dirty_decisions_once_and_records_the_sidecar() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let id = add(&w.catalog, vec![asset("2026/IMG_1.CR3", 1)]);
    w.catalog.set_decision(id, d(Flag::Pick, 4)).unwrap();

    let report = w.service.flush();
    let again = w.service.flush();

    assert_eq!(report.written, 1);
    assert_eq!(again.written, 0);
    assert_eq!(
        w.store.files.lock().unwrap()[Path::new("/lib/2026/IMG_1.CR3.xmp")],
        d(Flag::Pick, 4)
    );
    let photo = w.catalog.photo(id).unwrap().unwrap();
    assert_eq!(
        photo.assets.sidecars()[0].path,
        Path::new("2026/IMG_1.CR3.xmp")
    );
    assert_eq!(photo.assets.sidecars()[0].size, 100);
}

#[test]
fn a_change_after_reading_is_written_on_the_next_flush() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let id = add(&w.catalog, vec![asset("a.JPG", 1)]);
    w.catalog.set_decision(id, d(Flag::Pick, 1)).unwrap();
    let stale = w.catalog.dirty_decisions().unwrap();
    w.catalog.set_decision(id, d(Flag::Reject, 0)).unwrap();

    // A writer finishing for the older revision does not mark the newer one written.
    w.catalog.mark_sidecar_written(id, &stale[0].token).unwrap();

    assert_eq!(w.catalog.dirty_decisions().unwrap().len(), 1);
    w.service.flush();
    assert_eq!(
        w.store.files.lock().unwrap()[Path::new("/lib/a.JPG.xmp")],
        d(Flag::Reject, 0)
    );
}

#[test]
fn failures_are_reported_and_retried_later() {
    let w = world(
        FakeSidecars {
            broken: vec!["/lib/b.JPG.xmp".into()],
            ..Default::default()
        },
        SidecarNaming::FileExtension,
    );
    let ok = add(&w.catalog, vec![asset("a.JPG", 1)]);
    let bad = add(&w.catalog, vec![asset("b.JPG", 2)]);
    w.catalog.set_decision(ok, d(Flag::Pick, 0)).unwrap();
    w.catalog.set_decision(bad, d(Flag::Pick, 0)).unwrap();

    let report = w.service.flush();

    assert_eq!(report.written, 1);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].0, bad.0);
    assert_eq!(
        w.catalog.dirty_decisions().unwrap().len(),
        1,
        "still dirty, retried later"
    );
}

#[test]
fn the_worker_writes_once_after_a_burst_of_changes() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let id = add(&w.catalog, vec![asset("a.JPG", 1)]);
    w.service.start();
    // Let the startup catch-up flush (which finds nothing) finish first.
    std::thread::sleep(Duration::from_millis(100));

    for stars in 1..=5 {
        w.catalog
            .set_decision(id, d(Flag::Unflagged, stars))
            .unwrap();
        w.service.notify();
        std::thread::sleep(Duration::from_millis(50));
    }

    let deadline = Instant::now() + Duration::from_secs(5);
    while !w.catalog.dirty_decisions().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "worker did not write");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        w.store.files.lock().unwrap()[Path::new("/lib/a.JPG.xmp")],
        d(Flag::Unflagged, 5)
    );
    assert_eq!(
        *w.store.writes.lock().unwrap(),
        1,
        "debounced into one write"
    );
}

#[test]
fn status_counts_pending_and_failed_sidecars() {
    let w = world(
        FakeSidecars {
            broken: vec!["/lib/b.JPG.xmp".into()],
            ..Default::default()
        },
        SidecarNaming::FileExtension,
    );
    let ok = add(&w.catalog, vec![asset("a.JPG", 1)]);
    let bad = add(&w.catalog, vec![asset("b.JPG", 2)]);
    w.catalog.set_decision(ok, d(Flag::Pick, 0)).unwrap();
    w.catalog.set_decision(bad, d(Flag::Pick, 0)).unwrap();

    let before = w.service.status();
    w.service.flush();
    let after = w.service.status();

    assert_eq!(
        before,
        SidecarStatus {
            pending: 2,
            failed: 0,
            error: None,
            folder: Some("/lib".into()),
        }
    );
    assert_eq!(after.pending, 1, "the failed one is retried later");
    assert_eq!(after.failed, 1);
    assert_eq!(
        after.error.as_deref(),
        Some("cannot parse existing sidecar")
    );
}

#[test]
fn notify_and_flush_report_progress() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let id = add(&w.catalog, vec![asset("a.JPG", 1)]);
    w.catalog.set_decision(id, d(Flag::Pick, 0)).unwrap();

    w.service.notify();
    w.service.flush();

    let pending: Vec<usize> = w
        .events
        .0
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            AppEvent::SidecarProgress(s) => Some(s.pending),
            _ => None,
        })
        .collect();
    assert_eq!(pending, [1, 0]);
}

#[test]
fn in_place_every_file_of_a_pair_gets_a_sidecar() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let pair = add(
        &w.catalog,
        vec![asset("2026/IMG_1.CR3", 1), asset("2026/IMG_1.JPG", 2)],
    );
    let photo = w.catalog.photo(pair).unwrap().unwrap();

    assert_eq!(
        sidecar_paths(&photo, SidecarNaming::FileExtension, true),
        [
            PathBuf::from("2026/IMG_1.CR3.xmp"),
            PathBuf::from("2026/IMG_1.JPG.xmp")
        ]
    );
    // Lightroom-style names are shared by the pair.
    assert_eq!(
        sidecar_paths(&photo, SidecarNaming::BaseName, true),
        [PathBuf::from("2026/IMG_1.xmp")]
    );
    // In the library, one sidecar as before.
    assert_eq!(
        sidecar_paths(&photo, SidecarNaming::FileExtension, false),
        [PathBuf::from("2026/IMG_1.CR3.xmp")]
    );
}

#[test]
fn in_place_existing_sidecars_are_kept_up_to_date_too() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let id = add(
        &w.catalog,
        vec![
            asset("IMG_1.CR3", 1),
            asset("IMG_1.JPG", 2),
            asset("IMG_1.xmp", 3),
        ],
    );
    let photo = w.catalog.photo(id).unwrap().unwrap();

    assert_eq!(
        sidecar_paths(&photo, SidecarNaming::FileExtension, true),
        [
            PathBuf::from("IMG_1.xmp"),
            PathBuf::from("IMG_1.CR3.xmp"),
            PathBuf::from("IMG_1.JPG.xmp")
        ]
    );
}

#[test]
fn in_place_flush_writes_every_sidecar_of_the_photo() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let mut settings = w.settings.load_settings().unwrap();
    settings.open_folder = Some("/lib".into());
    w.settings.save_settings(&settings).unwrap();
    let pair = add(
        &w.catalog,
        vec![asset("IMG_1.CR3", 1), asset("IMG_1.JPG", 2)],
    );
    w.catalog.set_decision(pair, d(Flag::Pick, 3)).unwrap();

    let report = w.service.flush();

    assert_eq!(report.written, 1);
    let files = w.store.files.lock().unwrap();
    assert_eq!(files[Path::new("/lib/IMG_1.CR3.xmp")], d(Flag::Pick, 3));
    assert_eq!(files[Path::new("/lib/IMG_1.JPG.xmp")], d(Flag::Pick, 3));
    assert_eq!(
        w.catalog
            .photo(pair)
            .unwrap()
            .unwrap()
            .assets
            .sidecars()
            .len(),
        2
    );
}

#[test]
fn photos_without_a_decision_get_no_sidecar() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    add(&w.catalog, vec![asset("IMG_1.JPG", 1)]);

    assert_eq!(w.service.flush().written, 0);
    assert!(w.store.files.lock().unwrap().is_empty());
}

#[test]
fn picks_get_the_pick_label_and_others_none() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let pick = add(&w.catalog, vec![asset("a.JPG", 1)]);
    let reject = add(&w.catalog, vec![asset("b.JPG", 2)]);
    w.catalog.set_decision(pick, d(Flag::Pick, 0)).unwrap();
    w.catalog.set_decision(reject, d(Flag::Reject, 0)).unwrap();

    w.service.flush();

    let labels = w.store.labels.lock().unwrap();
    assert_eq!(labels[Path::new("/lib/a.JPG.xmp")], Some(ColorLabel::Green));
    assert_eq!(labels[Path::new("/lib/b.JPG.xmp")], None);
}

#[test]
fn the_pick_label_follows_the_settings() {
    let w = world(FakeSidecars::default(), SidecarNaming::FileExtension);
    let mut settings = w.settings.load_settings().unwrap();
    settings.labels.pick = Some(ColorLabel::Purple);
    w.settings.save_settings(&settings).unwrap();
    let pick = add(&w.catalog, vec![asset("a.JPG", 1)]);
    w.catalog.set_decision(pick, d(Flag::Pick, 0)).unwrap();

    w.service.flush();

    assert_eq!(
        w.store.labels.lock().unwrap()[Path::new("/lib/a.JPG.xmp")],
        Some(ColorLabel::Purple)
    );
}

#[test]
fn decisions_never_go_into_an_acr_sidecar() {
    let w = world(FakeSidecars::default(), SidecarNaming::BaseName);
    // Only Lightroom's Camera Raw file: the XMP is a new file beside it.
    let only_acr = add(
        &w.catalog,
        vec![asset("2026/IMG_1.CR2", 1), asset("2026/IMG_1.acr", 2)],
    );
    let photo = w.catalog.photo(only_acr).unwrap().unwrap();
    assert_eq!(
        sidecar_path(&photo, SidecarNaming::BaseName),
        Path::new("2026/IMG_1.xmp")
    );
    assert_eq!(
        sidecar_paths(&photo, SidecarNaming::BaseName, true),
        [
            PathBuf::from("2026/IMG_1.xmp"),
            // Nothing else: the .acr stays as Lightroom wrote it.
        ]
    );

    // With an XMP too, the XMP takes the decision.
    let both = add(
        &w.catalog,
        vec![
            asset("2026/IMG_2.CR2", 3),
            asset("2026/IMG_2.acr", 4),
            asset("2026/IMG_2.xmp", 5),
        ],
    );
    let photo = w.catalog.photo(both).unwrap().unwrap();
    assert_eq!(
        sidecar_path(&photo, SidecarNaming::BaseName),
        Path::new("2026/IMG_2.xmp")
    );
}
