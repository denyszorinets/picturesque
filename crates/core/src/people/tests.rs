use super::*;

/// A unit vector in 4 dimensions at `deg` degrees in the first plane.
fn at(deg: f32) -> Vec<f32> {
    let r = deg.to_radians();
    vec![r.cos(), r.sin(), 0.0, 0.0]
}

fn run(people: &mut People, faces: &[(Vec<f32>, Grade)]) -> Vec<Option<Assignment>> {
    faces.iter().map(|(s, g)| people.assign(s, *g)).collect()
}

#[test]
fn qualify_cases() {
    let cases = [
        (0.1, 0.9, Some(10.0), Grade::Seed),
        (0.1, 0.9, None, Grade::Seed),
        (0.1, 0.9, Some(-40.0), Grade::Seed),
        (0.1, 0.9, Some(45.0), Grade::Seed),
        (0.1, 0.9, Some(-50.0), Grade::Attach),
        (0.05, 0.9, Some(0.0), Grade::Attach),
        (0.1, 0.6, Some(0.0), Grade::Attach),
    ];
    for (side, score, yaw, grade) in cases {
        assert_eq!(qualify(side, score, yaw), grade, "{side} {score} {yaw:?}");
    }
}

/// Name, faces in order, and where each should go.
type Case = (
    &'static str,
    Vec<(Vec<f32>, Grade)>,
    Vec<Option<Assignment>>,
);

#[test]
fn grouping_cases() {
    use Assignment::New;
    use Grade::{Attach, Seed};
    // cos(60°) = 0.5 joins, cos(70°) = 0.34 does not.
    let cases: Vec<Case> = vec![
        (
            "alike faces join, others start a person",
            vec![(at(0.0), Seed), (at(30.0), Seed), (at(120.0), Seed)],
            vec![Some(New(0)), Some(New(0)), Some(New(1))],
        ),
        (
            // A~B and B~C but A not~C: the centroid of A and B is at 30°,
            // 70° from C.
            "no chaining",
            vec![(at(0.0), Seed), (at(60.0), Seed), (at(100.0), Seed)],
            vec![Some(New(0)), Some(New(0)), Some(New(1))],
        ),
        (
            "attach faces never start a person",
            vec![(at(0.0), Attach), (at(0.0), Seed), (at(50.0), Attach)],
            vec![None, Some(New(0)), Some(New(0))],
        ),
        (
            "attach faces need more likeness",
            vec![(at(0.0), Seed), (at(60.0), Attach)],
            vec![Some(New(0)), None],
        ),
        (
            "a seed like no one starts a person",
            vec![(at(0.0), Seed), (at(180.0), Seed), (at(90.0), Seed)],
            vec![Some(New(0)), Some(New(1)), Some(New(2))],
        ),
    ];
    for (name, faces, want) in cases {
        assert_eq!(run(&mut People::default(), &faces), want, "{name}");
    }
}

#[test]
fn thresholds_cases() {
    use Assignment::New;
    use Grade::{Attach, Seed};
    // A seed, then a weak and a good view 60° away (cos = 0.5).
    let faces = vec![(at(0.0), Seed), (at(60.0), Attach), (at(60.0), Seed)];
    let at_most = |join, attach| Thresholds { join, attach };
    let cases = [
        (
            "default",
            Thresholds::default(),
            [Some(New(0)), None, Some(New(0))],
        ),
        (
            "loose",
            at_most(0.45, 0.45),
            [Some(New(0)), Some(New(0)), Some(New(0))],
        ),
        (
            "strict",
            at_most(0.6, 0.6),
            [Some(New(0)), None, Some(New(1))],
        ),
    ];
    for (name, thresholds, want) in cases {
        let mut people = People::default().with_thresholds(thresholds);
        assert_eq!(run(&mut people, &faces), want, "{name}");
    }
}

#[test]
fn attach_faces_do_not_move_the_centroid() {
    let mut people = People::default();
    people.assign(&at(0.0), Grade::Seed);
    // Many weak faces at 50° would pull a moving centroid toward 50°.
    for _ in 0..10 {
        people.assign(&at(50.0), Grade::Attach);
    }
    assert_eq!(
        people.assign(&at(-55.0), Grade::Seed),
        Some(Assignment::New(0))
    );
}

#[test]
fn closest_reports_without_assigning() {
    let people = People::from_members([(3, at(0.0).as_slice())]);
    let (person, similarity) = people.closest(&at(60.0)).unwrap();
    assert_eq!(person, Assignment::Existing(3));
    assert!((similarity - 0.5).abs() < 1e-5);
    assert_eq!(people.len(), 1);
    assert!(People::default().closest(&at(0.0)).is_none());
}

#[test]
fn ties_choose_the_lowest_key() {
    let mut people = People::from_members([(7, at(10.0).as_slice()), (3, at(-10.0).as_slice())]);
    // Exactly between the two known people.
    assert_eq!(
        people.assign(&at(0.0), Grade::Seed),
        Some(Assignment::Existing(3))
    );
}

#[test]
fn incremental_equals_rebuild() {
    let faces: Vec<(Vec<f32>, Grade)> = [0.0, 20.0, 100.0, 10.0, 130.0, 250.0, 95.0]
        .iter()
        .map(|d| (at(*d), Grade::Seed))
        .collect();
    let all = run(&mut People::default(), &faces);
    // First run on the first four faces; store new people under ids.
    let mut first = People::default();
    let early = run(&mut first, &faces[..4]);
    let id = |a: Option<Assignment>| match a {
        Some(Assignment::New(k)) => 100 + k as i64,
        Some(Assignment::Existing(id)) => id,
        None => -1,
    };
    let members: Vec<(i64, &[f32])> = early
        .iter()
        .zip(&faces)
        .map(|(a, (s, _))| (id(*a), s.as_slice()))
        .collect();
    let mut later = People::from_members(members);
    let rest = run(&mut later, &faces[4..]);
    let resolved: Vec<i64> = rest
        .into_iter()
        .map(|a| match a {
            // New people of the second run follow those of the first.
            Some(Assignment::New(k)) => 100 + 2 + k as i64,
            other => id(other),
        })
        .collect();
    let want: Vec<i64> = all[4..].iter().map(|a| id(*a)).collect();
    assert_eq!(resolved, want);
    assert_eq!(later.len(), 3);
}

#[test]
fn confirmed_people_are_existing() {
    let mut people = People::default();
    assert_eq!(
        people.assign(&at(0.0), Grade::Seed),
        Some(Assignment::New(0))
    );
    people.confirm(&[42]);
    assert_eq!(
        people.assign(&at(5.0), Grade::Seed),
        Some(Assignment::Existing(42))
    );
    assert_eq!(
        people.assign(&at(150.0), Grade::Seed),
        Some(Assignment::New(0))
    );
}

#[test]
fn same_input_same_people() {
    let faces: Vec<(Vec<f32>, Grade)> = (0..40)
        .map(|i| (at((i * 37 % 360) as f32), Grade::Seed))
        .collect();
    assert_eq!(
        run(&mut People::default(), &faces),
        run(&mut People::default(), &faces)
    );
}

#[test]
fn unusable_signatures_get_no_person() {
    let mut people = People::default();
    assert_eq!(people.assign(&[0.0; 4], Grade::Seed), None);
    assert!(people.is_empty());
}
