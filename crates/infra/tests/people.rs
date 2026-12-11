//! People on SQLite: grouping storage, the person filter and best photos.

use std::path::PathBuf;

use picturesque_app::library::PhotoQuery;
use picturesque_app::ports::catalog::{AnalyzerId, PhotoCatalog, PhotoScore};
use picturesque_app::ports::people::{GroupedFace, GroupedPhoto, PeopleStore, PersonSummary};
use picturesque_core::hash::ContentHash;
use picturesque_core::media::MediaFormat;
use picturesque_core::people::Assignment;
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets, PhotoId};
use picturesque_infra::catalog::SqliteCatalog;
use serde_json::json;

const FACES: AnalyzerId = AnalyzerId {
    name: "faces",
    version: 3,
};

fn photo(catalog: &SqliteCatalog, n: u64) -> PhotoId {
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&n.to_le_bytes());
    catalog
        .insert_photo(&NewPhoto {
            metadata: Default::default(),
            assets: PhotoAssets::new(vec![Asset {
                format: MediaFormat::Jpeg,
                path: PathBuf::from(format!("{n}.jpg")),
                size: n,
                hash: ContentHash::from_bytes(b),
            }])
            .unwrap(),
        })
        .unwrap()
}

fn grouped(photo: PhotoId, faces: &[(u32, Assignment)]) -> GroupedPhoto {
    GroupedPhoto {
        photo,
        stamp: "s1".into(),
        faces: faces
            .iter()
            .map(|(face, person)| GroupedFace {
                face: *face,
                person: *person,
                seed: true,
            })
            .collect(),
    }
}

fn score(id: PhotoId, score: f32) -> PhotoScore {
    PhotoScore {
        id,
        score,
        aesthetic: None,
        critique: None,
        eyes_closed: None,
        faces: 1,
        keeper: false,
        reject: None,
    }
}

#[test]
fn new_people_get_ids_and_faces_are_listed_in_order() {
    let c = SqliteCatalog::open_in_memory().unwrap();
    let (a, b) = (photo(&c, 1), photo(&c, 2));
    use Assignment::{Existing, New};
    let ids = c
        .record_people(
            7,
            &[
                grouped(a, &[(0, New(0)), (1, New(1))]),
                grouped(b, &[(0, New(1))]),
            ],
        )
        .unwrap();
    assert_eq!(ids.len(), 2);
    assert!(ids[0] < ids[1]);
    let more = c
        .record_people(7, &[grouped(b, &[(0, Existing(ids[0])), (1, New(0))])])
        .unwrap();
    assert!(more[0] > ids[1], "ids are never reused");
    let faces: Vec<(i64, u32, i64)> = c
        .person_faces()
        .unwrap()
        .iter()
        .map(|f| (f.photo.0, f.face, f.person))
        .collect();
    assert_eq!(
        faces,
        vec![
            (a.0, 0, ids[0]),
            (a.0, 1, ids[1]),
            (b.0, 0, ids[0]),
            (b.0, 1, more[0])
        ]
    );
    // Photo `a` has two people; ids[0] is in both photos.
    assert_eq!(
        c.photo_people(a).unwrap(),
        vec![(0, ids[0], 2), (1, ids[1], 1)]
    );
}

#[test]
fn ungrouped_photos_follow_the_analysis() {
    let c = SqliteCatalog::open_in_memory().unwrap();
    let (a, b) = (photo(&c, 1), photo(&c, 2));
    for id in [a, b] {
        c.store_analysis(id, FACES, &json!({"faces": []})).unwrap();
    }
    let pending = c.ungrouped_photos(FACES, 10).unwrap();
    assert!(pending.iter().all(|u| !u.regrouped));
    assert_eq!(
        pending.iter().map(|u| u.photo).collect::<Vec<_>>(),
        vec![a, b]
    );
    let stamp = pending[0].stamp.clone();
    c.record_people(
        7,
        &[GroupedPhoto {
            photo: a,
            stamp,
            faces: vec![],
        }],
    )
    .unwrap();
    let pending = c.ungrouped_photos(FACES, 10).unwrap();
    assert_eq!(pending.iter().map(|u| u.photo).collect::<Vec<_>>(), vec![b]);
    assert_eq!(c.ungrouped_photos(FACES, 0).unwrap(), vec![]);
    // Another grouping version forgets everything once.
    assert!(!c.reset_people(7).unwrap());
    assert!(c.reset_people(8).unwrap());
    assert_eq!(c.ungrouped_photos(FACES, 10).unwrap().len(), 2);
}

#[test]
fn deleting_photos_forgets_their_faces() {
    let c = SqliteCatalog::open_in_memory().unwrap();
    let (a, b) = (photo(&c, 1), photo(&c, 2));
    let ids = c
        .record_people(
            7,
            &[
                grouped(a, &[(0, Assignment::New(0))]),
                grouped(b, &[(0, Assignment::New(1))]),
            ],
        )
        .unwrap();
    c.remove_photo(b).unwrap();
    assert_eq!(c.person_faces().unwrap().len(), 1);
    // The person of `b` stays, so faces can still join it, but is not
    // listed without photos.
    c.record_people(7, &[grouped(a, &[(0, Assignment::Existing(ids[1]))])])
        .unwrap();
    let listed: Vec<i64> = c.people(None, 1).unwrap().iter().map(|p| p.id).collect();
    assert_eq!(listed, vec![ids[1]]);
}

#[test]
fn people_and_the_person_filter() {
    let c = SqliteCatalog::open_in_memory().unwrap();
    let p: Vec<PhotoId> = (1..=4).map(|n| photo(&c, n)).collect();
    use Assignment::New;
    let ids = c
        .record_people(
            7,
            &[
                grouped(p[0], &[(0, New(0))]),
                grouped(p[1], &[(0, New(0)), (1, New(1))]),
                grouped(p[2], &[(0, New(0)), (1, New(1))]),
                grouped(p[3], &[(0, New(2))]),
            ],
        )
        .unwrap();
    c.replace_scores(&[score(p[0], 0.2), score(p[1], 0.9), score(p[2], 0.5)])
        .unwrap();
    let all = c.people(None, 2).unwrap();
    assert_eq!(
        all,
        vec![
            PersonSummary {
                id: ids[0],
                photos: 3,
                best_photo: p[1],
                best_face: 0
            },
            PersonSummary {
                id: ids[1],
                photos: 2,
                best_photo: p[1],
                best_face: 1
            },
        ]
    );
    // Within a filter, counts and the best photo follow the matching photos.
    let some = PhotoQuery {
        photo_ids: Some(vec![p[0].0, p[2].0]),
        collapse_series: Some(true),
        limit: Some(1),
        ..PhotoQuery::default()
    };
    let within = c.people(Some(&some), 1).unwrap();
    assert_eq!(within.len(), 2);
    assert_eq!((within[0].photos, within[0].best_photo), (2, p[2]));
    // The filter by person.
    let query = PhotoQuery {
        person: Some(ids[1]),
        ..PhotoQuery::default()
    };
    let shown: Vec<i64> = c
        .query(&query)
        .unwrap()
        .photos
        .iter()
        .map(|x| x.id)
        .collect();
    let mut shown = shown;
    shown.sort();
    assert_eq!(shown, vec![p[1].0, p[2].0]);
}
