use std::path::PathBuf;
use std::sync::Arc;

use picturesque_core::media::MediaFormat;
use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets, PhotoId};
use serde_json::{Value, json};

use super::{PeopleArgs, PeopleService};
use crate::analysis::faces::FaceAnalyzer;
use crate::api::Api;
use crate::ports::catalog::PhotoCatalog;
use crate::testing::{FakeMetadata, MemFs, TestWorld, fake_hash};

pub(super) fn world() -> TestWorld {
    TestWorld::new(MemFs::default(), FakeMetadata::default())
}

pub(super) fn add_photo(world: &TestWorld, n: u32) -> PhotoId {
    let name = format!("IMG_{n}.JPG");
    world
        .catalog
        .insert_photo(&NewPhoto {
            metadata: Default::default(),
            assets: PhotoAssets::new(vec![Asset {
                format: MediaFormat::Jpeg,
                path: PathBuf::from(&name),
                size: 1,
                hash: fake_hash(name.as_bytes()),
            }])
            .unwrap(),
        })
        .unwrap()
}

/// A face's signature: a unit vector at `deg` degrees.
pub(super) fn at(deg: f32) -> Vec<f32> {
    let r = deg.to_radians();
    vec![r.cos(), r.sin(), 0.0, 0.0]
}

/// A large, frontal face (a seed) or a small one (attach only).
pub(super) fn face(large: bool) -> Value {
    let side = if large { 0.2 } else { 0.03 };
    json!({"x": 0.1, "y": 0.2, "width": side, "height": side, "score": 0.9,
           "eyes_closed": false, "eye_openness": 0.3, "yaw": 5.0, "sharpness": 0.5})
}

/// Stores a faces analysis with one face per entry of `faces`.
pub(super) fn set_faces(world: &TestWorld, id: PhotoId, faces: &[(f32, bool)]) {
    let result = json!({
        "faces": faces.iter().map(|(_, large)| face(*large)).collect::<Vec<_>>(),
        "signatures": faces.iter().map(|(deg, _)| at(*deg)).collect::<Vec<_>>(),
    });
    world
        .catalog
        .store_analysis(id, FaceAnalyzer::ID, &result)
        .unwrap();
}

pub(super) fn service(world: &TestWorld) -> PeopleService {
    PeopleService::new(world.people.clone(), world.catalog.clone())
}

/// Person of the first face of each photo (`None` without one).
pub(super) fn person_of(service: &PeopleService, ids: &[PhotoId]) -> Vec<Option<i64>> {
    ids.iter()
        .map(|id| {
            service
                .photo_people(*id)
                .unwrap()
                .first()
                .map(|p| p.person_id)
        })
        .collect()
}

#[test]
fn alike_faces_are_one_person() {
    let world = world();
    let ids: Vec<PhotoId> = (0..3).map(|n| add_photo(&world, n)).collect();
    for (id, deg) in ids.iter().zip([0.0, 20.0, 120.0]) {
        set_faces(&world, *id, &[(deg, true)]);
    }
    let service = service(&world);
    assert_eq!(service.regroup().unwrap(), 3);
    let people = person_of(&service, &ids);
    assert_eq!(people[0], people[1]);
    assert_ne!(people[0], people[2]);
    // Only people with two photos or more are listed.
    let listed = service.people(&PeopleArgs::default()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].photos, 2);
    assert!(listed[0].face.is_some());
    assert_eq!(service.photo_people(ids[0]).unwrap()[0].photos, 2);
}

#[test]
fn new_faces_join_known_people_after_a_restart() {
    let world = world();
    let a = add_photo(&world, 1);
    set_faces(&world, a, &[(0.0, true)]);
    service(&world).regroup().unwrap();
    // A new service loads the people from the store.
    let restarted = service(&world);
    let b = add_photo(&world, 2);
    set_faces(&world, b, &[(15.0, true)]);
    assert_eq!(restarted.regroup().unwrap(), 1, "only the new photo");
    let people = person_of(&restarted, &[a, b]);
    assert_eq!(people[0], people[1]);
    assert_eq!(restarted.regroup().unwrap(), 0, "nothing left");
}

#[test]
fn a_new_analysis_is_grouped_again() {
    let world = world();
    let (a, b) = (add_photo(&world, 1), add_photo(&world, 2));
    set_faces(&world, a, &[(0.0, true)]);
    set_faces(&world, b, &[(10.0, true)]);
    let service = service(&world);
    service.regroup().unwrap();
    set_faces(&world, b, &[(150.0, true)]);
    assert_eq!(service.regroup().unwrap(), 1);
    let people = person_of(&service, &[a, b]);
    assert_ne!(people[0], people[1]);
}

#[test]
fn an_old_analysis_no_longer_shapes_people() {
    let world = world();
    let (a, b) = (add_photo(&world, 1), add_photo(&world, 2));
    set_faces(&world, a, &[(0.0, true)]);
    // Joins `a`: their centroid points to 25°.
    set_faces(&world, b, &[(50.0, true)]);
    let service = service(&world);
    service.regroup().unwrap();
    set_faces(&world, b, &[(150.0, true)]);
    service.regroup().unwrap();
    // -45° is 45° from `a` alone but 70° from the old centroid.
    let c = add_photo(&world, 3);
    set_faces(&world, c, &[(-45.0, true)]);
    service.regroup().unwrap();
    let cached = person_of(&service, &[a, c]);
    assert_eq!(cached[0], cached[1]);
    // A restart groups the same way.
    let d = add_photo(&world, 4);
    set_faces(&world, d, &[(-45.0, true)]);
    let restarted = PeopleService::new(world.people.clone(), world.catalog.clone());
    restarted.regroup().unwrap();
    assert_eq!(person_of(&restarted, &[d])[0], cached[0]);
}

#[test]
fn people_whose_photos_were_deleted_can_be_joined_again() {
    let world = world();
    let a = add_photo(&world, 1);
    set_faces(&world, a, &[(0.0, true)]);
    let service = service(&world);
    service.regroup().unwrap();
    let before = person_of(&service, &[a])[0];
    world.catalog.remove_photo(a).unwrap();
    world.people.forget_photo(a);
    let b = add_photo(&world, 2);
    set_faces(&world, b, &[(5.0, true)]);
    assert_eq!(service.regroup().unwrap(), 1);
    assert_eq!(person_of(&service, &[b])[0], before);
}

#[test]
fn small_faces_join_but_never_start_a_person() {
    let world = world();
    let ids: Vec<PhotoId> = (0..3).map(|n| add_photo(&world, n)).collect();
    set_faces(&world, ids[0], &[(90.0, false)]);
    set_faces(&world, ids[1], &[(0.0, true)]);
    set_faces(&world, ids[2], &[(10.0, false)]);
    let service = service(&world);
    service.regroup().unwrap();
    let people = person_of(&service, &ids);
    assert_eq!(people[0], None);
    assert_eq!(people[2], people[1]);
}

#[test]
fn the_api_lists_people_and_filters_by_photo() {
    let world = world();
    let ids: Vec<PhotoId> = (0..3).map(|n| add_photo(&world, n)).collect();
    for id in &ids {
        set_faces(&world, *id, &[(0.0, true), (120.0, true)]);
    }
    let api = Api::new(world.context()).unwrap();
    api.regroup_people().unwrap();
    let listed = api.call("people", Value::Null).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 2);
    let none = api
        .call("people", json!({ "filter": { "photo_ids": [ids[0].0] } }))
        .unwrap();
    assert_eq!(none, json!([]), "one photo is not enough");
    let detail = api
        .call("get_photo", json!({ "photo_id": ids[1].0 }))
        .unwrap();
    let people = detail["people"].as_array().unwrap();
    assert_eq!(people.len(), 2);
    assert_eq!(people[0]["face"], 0);
    assert_eq!(people[0]["photos"], 3);
}

#[test]
fn a_new_grouping_version_starts_over() {
    let world = world();
    let a = add_photo(&world, 1);
    set_faces(&world, a, &[(0.0, true)]);
    let service = service(&world);
    service.regroup().unwrap();
    // Grouped under an older version: everything is grouped again.
    use crate::ports::people::PeopleStore;
    assert!(world.people.reset_people(1).unwrap());
    let restarted = PeopleService::new(world.people.clone(), Arc::clone(&world.catalog) as _);
    assert_eq!(restarted.regroup().unwrap(), 1);
}
