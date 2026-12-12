use picturesque_core::photo::PhotoId;
use serde_json::{Value, json};

use super::super::tests::{add_photo, at, person_of, service, set_faces, world};
use super::{MergePeopleArgs, RenamePersonArgs, UnmergePersonArgs};
use crate::analysis::faces::FaceAnalyzer;
use crate::api::{Api, ApiErrorCode};
use crate::people::{PeopleArgs, PeopleService};
use crate::ports::catalog::PhotoCatalog;
use crate::ports::people::PeopleStore;
use crate::testing::TestWorld;

/// Two people: photos 0-1 show one (0°, 10°), photos 2-3 another (120°,
/// 130°). Returns the photos, grouped.
fn two_people(world: &TestWorld, service: &PeopleService) -> Vec<PhotoId> {
    let ids: Vec<PhotoId> = (0..4).map(|n| add_photo(world, n)).collect();
    for (id, deg) in ids.iter().zip([0.0, 10.0, 120.0, 130.0]) {
        set_faces(world, *id, &[(deg, true)]);
    }
    service.regroup().unwrap();
    ids
}

/// Forgets the grouping, as a new grouping version does, and groups again.
fn regroup_all(world: &TestWorld) -> PeopleService {
    assert!(world.people.reset_people(1).unwrap());
    let service = service(world);
    service.regroup().unwrap();
    service
}

/// Moves each photo's one face a little and analyzes it again.
fn shift_faces(world: &TestWorld, ids: &[PhotoId], degs: &[f32]) {
    for (id, deg) in ids.iter().zip(degs) {
        let result = json!({
            "faces": [{"x": 0.11, "y": 0.21, "width": 0.19, "height": 0.2, "score": 0.9,
                       "eyes_closed": false, "eye_openness": 0.3, "yaw": 5.0,
                       "sharpness": 0.5}],
            "signatures": [at(*deg)],
        });
        world
            .catalog
            .store_analysis(*id, FaceAnalyzer::ID, &result)
            .unwrap();
    }
}

fn rename(service: &PeopleService, id: i64, name: Option<&str>) {
    service
        .rename(&RenamePersonArgs {
            id,
            name: name.map(str::to_owned),
        })
        .unwrap();
}

fn names(service: &PeopleService) -> Vec<(u32, Option<String>)> {
    service
        .people(&PeopleArgs::default())
        .unwrap()
        .into_iter()
        .map(|p| (p.photos, p.name))
        .collect()
}

#[test]
fn a_name_survives_a_regroup() {
    let world = world();
    let service = service(&world);
    let ids = two_people(&world, &service);
    let ana = person_of(&service, &ids[..1])[0].unwrap();
    rename(&service, ana, Some("  Ana "));
    assert_eq!(
        service.photo_people(ids[0]).unwrap()[0].name.as_deref(),
        Some("Ana")
    );

    let regrouped = regroup_all(&world);
    let people = person_of(&regrouped, &ids);
    assert_eq!(
        people[..2],
        [Some(ana), Some(ana)],
        "the named person keeps its id"
    );
    assert_ne!(people[2], Some(ana));
    assert!(names(&regrouped).contains(&(2, Some("Ana".into()))));
}

#[test]
fn a_name_survives_a_new_faces_analysis() {
    let world = world();
    let service = service(&world);
    let ids = two_people(&world, &service);
    let ana = person_of(&service, &ids[..1])[0].unwrap();
    rename(&service, ana, Some("Ana"));
    // A new analyzer finds slightly different boxes and signatures.
    shift_faces(&world, &ids, &[3.0, 12.0, 118.0, 133.0]);
    let regrouped = regroup_all(&world);
    assert_eq!(person_of(&regrouped, &ids[..2]), [Some(ana), Some(ana)]);
}

#[test]
fn pinned_faces_shape_the_person_from_the_start() {
    let world = world();
    let service = service(&world);
    // The first photo is analyzed only after the person was named.
    let first = add_photo(&world, 9);
    let ids = two_people(&world, &service);
    let ana = person_of(&service, &ids[..1])[0].unwrap();
    rename(&service, ana, Some("Ana"));
    set_faces(&world, first, &[(5.0, true)]);
    // Grouped first, it already finds the named person.
    let regrouped = regroup_all(&world);
    assert_eq!(person_of(&regrouped, &[first]), [Some(ana)]);
}

#[test]
fn clearing_a_name_lets_the_person_go() {
    let world = world();
    let service = service(&world);
    let ids = two_people(&world, &service);
    let ana = person_of(&service, &ids[..1])[0].unwrap();
    rename(&service, ana, Some("Ana"));
    rename(&service, ana, Some(" "));
    assert!(world.people.pins().unwrap().is_empty());
    let regrouped = regroup_all(&world);
    assert_ne!(person_of(&regrouped, &ids[..1]), [Some(ana)]);
}

#[test]
fn merging_shows_one_person_and_unmerging_two() {
    let world = world();
    let service = service(&world);
    let ids = two_people(&world, &service);
    let people = person_of(&service, &ids);
    let (a, b) = (people[0].unwrap(), people[2].unwrap());
    rename(&service, b, Some("Bo"));
    service
        .merge(&MergePeopleArgs {
            into: a,
            from: vec![b],
        })
        .unwrap();
    assert_eq!(
        names(&service),
        [(4, Some("Bo".into()))],
        "takes the name of b"
    );
    assert_eq!(person_of(&service, &ids[2..]), [Some(a), Some(a)]);
    assert_eq!(service.photo_people(ids[3]).unwrap()[0].photos, 4);

    // Renaming by the merged id renames the person shown.
    rename(&service, b, Some("Bob"));
    assert_eq!(names(&service), [(4, Some("Bob".into()))]);

    // The merge survives a regroup.
    let regrouped = regroup_all(&world);
    assert_eq!(names(&regrouped), [(4, Some("Bob".into()))]);

    regrouped.unmerge(&UnmergePersonArgs { id: b }).unwrap();
    // b shows its own name again.
    assert_eq!(
        names(&regrouped),
        [(2, Some("Bob".into())), (2, Some("Bo".into()))]
    );
    assert_eq!(person_of(&regrouped, &ids[2..]), [Some(b), Some(b)]);
}

#[test]
fn merging_into_a_merged_person_moves_its_people_along() {
    let world = world();
    let service = service(&world);
    let ids: Vec<PhotoId> = (0..6).map(|n| add_photo(&world, n)).collect();
    for (id, deg) in ids.iter().zip([0.0, 5.0, 120.0, 125.0, 240.0, 245.0]) {
        set_faces(&world, *id, &[(deg, true)]);
    }
    service.regroup().unwrap();
    let p: Vec<i64> = person_of(&service, &ids).into_iter().flatten().collect();
    let merge = |into, from| service.merge(&MergePeopleArgs { into, from }).unwrap();
    merge(p[0], vec![p[2]]);
    merge(p[4], vec![p[0]]);
    assert_eq!(person_of(&service, &ids), vec![Some(p[4]); 6]);
}

#[test]
fn the_api_refuses_bad_decisions() {
    let world = world();
    let api = Api::new(world.context()).unwrap();
    let ids: Vec<PhotoId> = (0..4).map(|n| add_photo(&world, n)).collect();
    for (id, deg) in ids.iter().zip([0.0, 10.0, 120.0, 130.0]) {
        set_faces(&world, *id, &[(deg, true)]);
    }
    api.regroup_people().unwrap();
    let listed = api.call("people", Value::Null).unwrap();
    let a = listed[0]["id"].as_i64().unwrap();
    let b = listed[1]["id"].as_i64().unwrap();
    let code = |command: &str, args: Value| api.call(command, args).unwrap_err().code;
    let long = "x".repeat(101);
    let cases = [
        (
            "rename_person",
            json!({"id": 999, "name": "A"}),
            ApiErrorCode::NotFound,
        ),
        (
            "rename_person",
            json!({"id": a, "name": long}),
            ApiErrorCode::InvalidArguments,
        ),
        (
            "merge_people",
            json!({"into": a, "from": [a]}),
            ApiErrorCode::InvalidArguments,
        ),
        (
            "merge_people",
            json!({"into": a, "from": [999]}),
            ApiErrorCode::NotFound,
        ),
        (
            "unmerge_person",
            json!({"id": a}),
            ApiErrorCode::InvalidArguments,
        ),
    ];
    for (command, args, want) in cases {
        assert_eq!(code(command, args.clone()), want, "{command} {args}");
    }
    assert_eq!(
        api.call("rename_person", json!({"id": a, "name": "Ana"}))
            .unwrap(),
        Value::Null
    );
    api.call("merge_people", json!({"into": a, "from": [b]}))
        .unwrap();
    assert_eq!(
        code("merge_people", json!({"into": b, "from": [a]})),
        ApiErrorCode::InvalidArguments,
        "b is merged into a"
    );
    let detail = api
        .call("get_photo", json!({ "photo_id": ids[2].0 }))
        .unwrap();
    assert_eq!(detail["people"][0]["person_id"], a);
    assert_eq!(detail["people"][0]["name"], "Ana");
}

#[test]
fn a_running_service_finds_pinned_faces_analyzed_late() {
    let world = world();
    let service = service(&world);
    let ids = two_people(&world, &service);
    let ana = person_of(&service, &ids[..1])[0].unwrap();
    rename(&service, ana, Some("Ana"));
    // A new faces analyzer: every photo waits for its new analysis.
    let old = crate::ports::catalog::AnalyzerId {
        version: FaceAnalyzer::ID.version - 1,
        ..FaceAnalyzer::ID
    };
    for id in &ids {
        world.catalog.store_analysis(*id, old, &json!({})).unwrap();
    }
    assert!(world.people.reset_people(1).unwrap());
    *service.people.lock().unwrap() = None;
    assert_eq!(service.regroup().unwrap(), 0);
    // The new analysis arrives in steps, the other person first.
    shift_faces(&world, &ids[2..], &[118.0, 133.0]);
    assert_eq!(service.regroup().unwrap(), 2);
    shift_faces(&world, &ids[..1], &[3.0]);
    assert_eq!(service.regroup().unwrap(), 1);
    // The pinned face analyzed late shapes the person: a new face joins.
    let late = add_photo(&world, 9);
    set_faces(&world, late, &[(8.0, true)]);
    service.regroup().unwrap();
    assert_eq!(person_of(&service, &[ids[0], late]), [Some(ana), Some(ana)]);
}

#[test]
fn naming_skips_faces_of_a_newer_analysis() {
    let world = world();
    let service = service(&world);
    let ids = two_people(&world, &service);
    let ana = person_of(&service, &ids[..1])[0].unwrap();
    // Analyzed again but not grouped yet: its face index may mean another
    // face now.
    shift_faces(&world, &ids[..1], &[3.0]);
    rename(&service, ana, Some("Ana"));
    let pinned: Vec<PhotoId> = world
        .people
        .pins()
        .unwrap()
        .iter()
        .map(|p| p.photo)
        .collect();
    assert_eq!(pinned, [ids[1]]);
}
