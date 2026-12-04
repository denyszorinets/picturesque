use std::path::{Path, PathBuf};

use picturesque_core::decision::{Decision, Flag};
use picturesque_core::media::MediaFormat;
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets};

use super::*;
use crate::rejects::RejectsService;
use crate::settings::Settings;
use crate::testing::{FakeMetadata, MemFs, TestWorld, fake_hash};

struct Setup {
    world: TestWorld,
    service: Arc<RejectDeleteService>,
    rejects: RejectsService,
}

fn asset(path: &str, format: MediaFormat, content: &[u8]) -> Asset {
    Asset {
        format,
        path: PathBuf::from(path),
        size: content.len() as u64,
        hash: fake_hash(content),
    }
}

/// A library with these photos, in this order (the first four are rejects):
///
/// 0. RAW + JPEG + sidecar, in place
/// 1. JPEG already in `_Rejected`
/// 2. JPEG whose file changed since the import
/// 3. JPEG whose files are gone already
/// 4. a kept JPEG
fn setup() -> (Setup, Vec<PhotoId>) {
    let fs = MemFs::new()
        .file("/lib/2026/a.CR3", b"raw a")
        .file("/lib/2026/a.JPG", b"jpg a")
        .file("/lib/2026/a.CR3.xmp", b"xmp a")
        .file("/lib/_Rejected/2026/b.JPG", b"jpg b")
        .file("/lib/2026/c.JPG", b"edited elsewhere")
        .file("/lib/2026/e.JPG", b"jpg e")
        .file("/cache/keep.txt", b"x");
    let world = TestWorld::new(fs, FakeMetadata::default());
    world
        .settings
        .save_settings(&Settings {
            library_root: Some("/lib".into()),
            ..Default::default()
        })
        .unwrap();
    let add = |assets: Vec<Asset>| {
        world
            .catalog
            .insert_photo(&NewPhoto {
                metadata: Default::default(),
                assets: PhotoAssets::new(assets).unwrap(),
            })
            .unwrap()
    };
    let ids = vec![
        add(vec![
            asset("2026/a.CR3", MediaFormat::Raw, b"raw a"),
            asset("2026/a.JPG", MediaFormat::Jpeg, b"jpg a"),
            asset("2026/a.CR3.xmp", MediaFormat::Xmp, b"xmp a"),
        ]),
        add(vec![asset(
            "_Rejected/2026/b.JPG",
            MediaFormat::Jpeg,
            b"jpg b",
        )]),
        add(vec![asset("2026/c.JPG", MediaFormat::Jpeg, b"jpg c")]),
        add(vec![asset("2026/d.JPG", MediaFormat::Jpeg, b"jpg d")]),
        add(vec![asset("2026/e.JPG", MediaFormat::Jpeg, b"jpg e")]),
    ];
    for id in &ids[..4] {
        flag(&world, *id, Flag::Reject);
    }
    let thumbnails = Arc::new(ThumbnailService::new(
        world.catalog.clone(),
        world.settings.clone(),
        world.fs.clone(),
        world.decoder.clone(),
        PathBuf::from("/cache"),
    ));
    let series = Arc::new(SeriesService::new(
        world.catalog.clone(),
        world.settings.clone(),
        world.events.clone(),
    ));
    let rejects = RejectsService::new(
        world.catalog.clone(),
        world.fs.clone(),
        world.settings.clone(),
    );
    let service = Arc::new(RejectDeleteService::new(
        world.catalog.clone(),
        world.fs.clone(),
        world.settings.clone(),
        world.events.clone(),
        thumbnails,
        series,
        rejects.running_lock(),
    ));
    (
        Setup {
            world,
            service,
            rejects,
        },
        ids,
    )
}

fn flag(world: &TestWorld, id: PhotoId, flag: Flag) {
    world
        .catalog
        .set_decision(
            id,
            Decision {
                flag,
                ..Default::default()
            },
        )
        .unwrap();
}

fn exists(world: &TestWorld, path: &str) -> bool {
    world.fs.exists(Path::new(path))
}

fn confirmed(service: &RejectDeleteService) -> DeleteRejectsArgs {
    let plan = service.plan().unwrap();
    DeleteRejectsArgs {
        expected_photos: plan.photos,
    }
}

#[test]
fn the_plan_counts_every_reject_wherever_it_is() {
    let (s, _) = setup();

    let plan = s.service.plan().unwrap();

    assert_eq!(plan.photos, 4);
    assert_eq!(plan.files, 6);
    assert_eq!(plan.bytes, 5 * 6);
    assert_eq!(plan.in_rejected, 1);
    assert_eq!(plan.missing_files, 1, "d.JPG is gone");
    assert_eq!(plan.remembered, 0);
}

#[test]
fn deletes_rejects_and_keeps_the_rest() {
    let (s, ids) = setup();

    let status = s.service.run_now(confirmed(&s.service)).unwrap();

    assert_eq!(status.state, RejectDeleteState::Completed);
    assert_eq!((status.done, status.total), (4, 4));
    // a and b are deleted; d had nothing left; c changed and stays.
    assert_eq!((status.deleted, status.gone), (2, 1));
    assert_eq!(status.files, 4);
    assert_eq!(status.bytes, 20);
    assert_eq!(status.kept.len(), 1);
    assert_eq!(status.kept[0].photo_id, ids[2].0);
    assert!(status.kept[0].reason.contains("changed since"));
    for gone in [
        "/lib/2026/a.CR3",
        "/lib/2026/a.JPG",
        "/lib/2026/a.CR3.xmp",
        "/lib/_Rejected/2026/b.JPG",
    ] {
        assert!(!exists(&s.world, gone), "{gone}");
    }
    assert!(exists(&s.world, "/lib/2026/c.JPG"), "changed file stays");
    assert!(exists(&s.world, "/lib/2026/e.JPG"), "kept photo stays");
    let c = &s.world.catalog;
    assert!(c.photo(ids[0]).unwrap().is_none());
    assert!(c.photo(ids[1]).unwrap().is_none());
    assert!(c.photo(ids[2]).unwrap().is_some());
    assert!(c.photo(ids[3]).unwrap().is_none());
    assert!(c.photo(ids[4]).unwrap().is_some());
}

#[test]
fn remembers_the_hashes_of_deleted_media_but_not_of_kept_photos() {
    let (s, _) = setup();
    s.service.run_now(confirmed(&s.service)).unwrap();
    let c = &s.world.catalog;

    // a's RAW and JPEG, b, and d (gone by hand); not the sidecar, not c.
    assert_eq!(c.deleted_media_count().unwrap(), 4);
    assert!(
        c.deleted_media_date(&fake_hash(b"raw a"))
            .unwrap()
            .is_some()
    );
    assert!(
        c.deleted_media_date(&fake_hash(b"jpg b"))
            .unwrap()
            .is_some()
    );
    assert!(
        c.deleted_media_date(&fake_hash(b"jpg d"))
            .unwrap()
            .is_some()
    );
    assert!(
        c.deleted_media_date(&fake_hash(b"xmp a"))
            .unwrap()
            .is_none()
    );
    assert!(
        c.deleted_media_date(&fake_hash(b"jpg c"))
            .unwrap()
            .is_none()
    );
    assert_eq!(s.service.plan().unwrap().remembered, 4);
}

#[test]
fn keeps_a_photo_that_is_not_a_reject_any_more() {
    let (s, ids) = setup();
    flag(&s.world, ids[0], Flag::Pick);

    let result = s.service.remove(Path::new("/lib"), ids[0]);

    assert!(result.is_err_and(|e| e.contains("not a reject")));
    assert!(exists(&s.world, "/lib/2026/a.JPG"));
    assert!(s.world.catalog.photo(ids[0]).unwrap().is_some());
}

#[test]
fn keeps_a_photo_with_a_path_outside_the_library() {
    let (s, _) = setup();
    let id = s
        .world
        .catalog
        .insert_photo(&NewPhoto {
            metadata: Default::default(),
            assets: PhotoAssets::new(vec![asset("../out.JPG", MediaFormat::Jpeg, b"out")]).unwrap(),
        })
        .unwrap();
    flag(&s.world, id, Flag::Reject);
    s.world.fs.write(Path::new("/out.JPG"), b"out");

    let result = s.service.remove(Path::new("/lib"), id);

    assert!(result.is_err_and(|e| e.contains("outside the library")));
    assert!(exists(&s.world, "/out.JPG"));
}

#[test]
fn stops_between_photos_when_cancelled() {
    let (s, _) = setup();
    let args = confirmed(&s.service);
    let (root, ids) = s.service.begin(args).unwrap();
    s.service.cancel();

    s.service.run(&root, &ids);

    let status = s.service.status();
    assert_eq!(status.state, RejectDeleteState::Cancelled);
    assert_eq!(status.done, 0);
    assert!(exists(&s.world, "/lib/2026/a.JPG"));
}

#[test]
fn refuses_when_the_rejects_changed_since_the_plan() {
    let (s, ids) = setup();
    let args = confirmed(&s.service);
    flag(&s.world, ids[4], Flag::Reject);

    let result = s.service.run_now(args);

    assert!(matches!(result, Err(RejectDeleteError::Invalid(m)) if m.contains("changed")));
    assert!(exists(&s.world, "/lib/2026/a.JPG"));
}

#[test]
fn refuses_in_a_folder_session() {
    let (s, _) = setup();
    s.world
        .settings
        .save_settings(&Settings {
            library_root: Some("/lib".into()),
            open_folder: Some("/lib".into()),
            ..Default::default()
        })
        .unwrap();

    assert!(matches!(
        s.service.plan(),
        Err(RejectDeleteError::Invalid(_))
    ));
}

#[test]
fn refuses_when_the_library_folder_cannot_be_read() {
    let (s, _) = setup();
    s.world
        .settings
        .save_settings(&Settings {
            library_root: Some("/not-mounted".into()),
            ..Default::default()
        })
        .unwrap();

    assert!(
        matches!(s.service.plan(), Err(RejectDeleteError::Invalid(m)) if m.contains("cannot be read"))
    );
    assert!(exists(&s.world, "/lib/2026/a.JPG"));
}

#[test]
fn no_move_while_a_deletion_holds_the_lock() {
    let (s, _) = setup();
    let lock = s.rejects.running_lock();
    let _held = lock.lock().unwrap();

    assert!(s.rejects.move_rejects().is_err());
    assert!(matches!(
        s.service.run_now(confirmed(&s.service)),
        Err(RejectDeleteError::Busy)
    ));
}

#[test]
fn evicts_the_cached_thumbnails_of_deleted_photos() {
    let (s, _) = setup();
    let cache = |hash: &[u8]| {
        format!(
            "/cache/v{}/grid/{}/{}.jpg",
            crate::thumbnails::CACHE_VERSION,
            &fake_hash(hash).to_hex()[..2],
            fake_hash(hash).to_hex()
        )
    };
    let (gone, kept) = (cache(b"jpg a"), cache(b"jpg e"));
    s.world.fs.write(Path::new(&gone), b"thumb");
    s.world.fs.write(Path::new(&kept), b"thumb");

    s.service.run_now(confirmed(&s.service)).unwrap();

    assert!(!exists(&s.world, &gone));
    assert!(exists(&s.world, &kept));
}
