//! How well people are grouped at other thresholds, measured against the
//! people you named and merged (issue #335, ADR-0021, ADR-0022).
//!
//!     cargo run --release -p picturesque-infra --example eval_people -- <catalog.sqlite>
//!
//! The catalog is copied to a temporary folder first and only the copy is
//! opened, so your catalog is never changed. Nothing leaves the machine and
//! only totals are printed: no names, no photos.
//!
//! Faces pinned by naming or merging are the ground truth. For each pair of
//! thresholds the whole library is grouped from scratch, as the app does
//! after a version change but without pins, and two rates are printed:
//! *split*, the share of pairs of faces of the same person that ended up
//! apart, and *joined*, the share of pairs of faces of people with
//! different names that ended up together.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use picturesque_app::analysis::faces::{FaceAnalyzer, faces, signatures};
use picturesque_app::ports::catalog::PhotoCatalog;
use picturesque_app::ports::people::PeopleStore;
use picturesque_core::people::eval::{Judged, score};
use picturesque_core::people::{
    Assignment, FaceRect, Grade, PERSON_ATTACH, PERSON_JOIN, People, Thresholds, match_pins,
    qualify,
};
use picturesque_core::photo::PhotoId;
use picturesque_infra::catalog::SqliteCatalog;

const JOIN: [f32; 5] = [0.35, 0.40, 0.45, 0.50, 0.55];
const ATTACH: [f32; 5] = [0.45, 0.50, 0.55, 0.60, 0.65];

/// One face of the library, in grouping order.
struct Face {
    photo: PhotoId,
    signature: Vec<f32>,
    grade: Grade,
    /// The person shown for the face, when it is pinned.
    truth: Option<i64>,
}

/// The result at one pair of thresholds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Row {
    join: f32,
    attach: f32,
    split: f64,
    joined: f64,
    people: usize,
}

/// What `eval_people` found.
#[derive(Debug)]
struct Report {
    faces: usize,
    photos: usize,
    pinned: usize,
    people: usize,
    named: usize,
    rows: Vec<Row>,
}

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: eval_people <catalog.sqlite>");
        std::process::exit(2);
    };
    let r = report(Path::new(&path));
    println!(
        "{} faces in {} photos; {} pinned faces of {} people ({} named)",
        r.faces, r.photos, r.pinned, r.people, r.named
    );
    if r.rows.is_empty() {
        println!("Name or merge some people in the app first: they are the ground truth.");
        return;
    }
    println!("\n join  attach  split  joined  people   (* = current)");
    for row in &r.rows {
        let current = row.join == PERSON_JOIN && row.attach == PERSON_ATTACH;
        println!(
            " {:.2}  {:.2}   {:5.1}%  {:5.1}%  {:6} {}",
            row.join,
            row.attach,
            row.split * 100.0,
            row.joined * 100.0,
            row.people,
            if current { "*" } else { "" },
        );
    }
}

/// Groups a copy of the catalog at `path` over the grid of thresholds.
fn report(path: &Path) -> Report {
    let copy = copy_catalog(path);
    let catalog = SqliteCatalog::open(&copy.join("catalog.sqlite")).expect("open the copy");
    let (faces, names) = library(&catalog);
    drop(catalog);
    let _ = std::fs::remove_dir_all(&copy);

    let truths: HashSet<i64> = faces.iter().filter_map(|f| f.truth).collect();
    let pinned = faces.iter().filter(|f| f.truth.is_some()).count();
    let mut rows = Vec::new();
    if pinned >= 2 {
        for join in JOIN {
            // Attach faces never move a centroid: one pass per join
            // threshold serves every attach threshold.
            let run = group(&faces, join);
            for attach in ATTACH {
                let groups: Vec<Option<i64>> = run
                    .iter()
                    .map(|r| match *r {
                        Placed::Seed(g) => Some(g),
                        Placed::Attach(g, s) if s >= attach => Some(g),
                        _ => None,
                    })
                    .collect();
                let judged: Vec<Judged> = faces
                    .iter()
                    .zip(&groups)
                    .filter_map(|(f, g)| {
                        let person = f.truth?;
                        Some(Judged {
                            person,
                            name: names.get(&person).map(String::as_str),
                            group: *g,
                        })
                    })
                    .collect();
                let s = score(&judged);
                rows.push(Row {
                    join,
                    attach,
                    split: s.split_rate(),
                    joined: s.join_rate(),
                    people: listed(&faces, &groups),
                });
            }
        }
    }
    Report {
        faces: faces.len(),
        photos: faces.iter().map(|f| f.photo).collect::<HashSet<_>>().len(),
        pinned,
        people: truths.len(),
        named: truths.iter().filter(|p| names.contains_key(p)).count(),
        rows,
    }
}

/// Copies the catalog and its write-ahead log into a new temporary folder.
fn copy_catalog(path: &Path) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("picturesque-eval-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary folder");
    std::fs::copy(path, dir.join("catalog.sqlite")).expect("copy the catalog");
    for suffix in ["-wal", "-shm"] {
        let mut side = path.as_os_str().to_owned();
        side.push(suffix);
        let side = PathBuf::from(side);
        if side.exists() {
            std::fs::copy(&side, dir.join(format!("catalog.sqlite{suffix}"))).expect("copy");
        }
    }
    dir
}

/// Every face with a signature, by photo and face, with the person shown
/// for pinned faces; and the names of the people shown.
fn library(catalog: &SqliteCatalog) -> (Vec<Face>, HashMap<i64, String>) {
    let mut results = catalog
        .analysis_results(FaceAnalyzer::ID)
        .expect("faces analysis");
    results.sort_by_key(|(id, _)| *id);
    let mut pins: BTreeMap<PhotoId, Vec<(FaceRect, i64)>> = BTreeMap::new();
    for pin in catalog.pins().expect("pins") {
        pins.entry(pin.photo)
            .or_default()
            .push((pin.rect, pin.person));
    }
    let mut shown: HashMap<i64, i64> = HashMap::new();
    let mut names: HashMap<i64, String> = HashMap::new();
    for person in pins.values().flatten().map(|(_, p)| *p) {
        if shown.contains_key(&person) {
            continue;
        }
        let record = catalog
            .person(person)
            .expect("person")
            .expect("pinned person");
        let target = record.merged_into.unwrap_or(person);
        shown.insert(person, target);
        if let Some(name) = catalog.person(target).expect("person").and_then(|r| r.name) {
            names.insert(target, name);
        }
    }
    let mut out = Vec::new();
    for (photo, result) in &results {
        let views = faces(result).unwrap_or_default();
        let signatures = signatures(result);
        let mut truth: HashMap<usize, i64> = HashMap::new();
        if let Some(photo_pins) = pins.get(photo) {
            let rects: Vec<FaceRect> = views
                .iter()
                .map(|v| FaceRect {
                    x: v.x,
                    y: v.y,
                    width: v.width,
                    height: v.height,
                })
                .collect();
            let pin_rects: Vec<FaceRect> = photo_pins.iter().map(|(r, _)| *r).collect();
            for (held, (_, person)) in match_pins(&pin_rects, &rects).into_iter().zip(photo_pins) {
                if let Some(face) = held {
                    truth.insert(face, shown[person]);
                }
            }
        }
        for (i, view) in views.iter().enumerate() {
            let Some(Some(signature)) = signatures.get(i) else {
                continue;
            };
            out.push(Face {
                photo: *photo,
                signature: signature.clone(),
                grade: qualify(view.width.max(view.height), view.score, view.yaw),
                truth: truth.get(&i).copied(),
            });
        }
    }
    (out, names)
}

/// Where one face went in a grouping at one join threshold.
#[derive(Clone, Copy)]
enum Placed {
    Seed(i64),
    /// The closest person and how alike: joins at an attach threshold up
    /// to that similarity.
    Attach(i64, f32),
    Nowhere,
}

fn group(faces: &[Face], join: f32) -> Vec<Placed> {
    let mut people = People::default().with_thresholds(Thresholds {
        join,
        attach: PERSON_ATTACH,
    });
    let key = |a: Assignment| match a {
        Assignment::New(k) => k as i64,
        Assignment::Existing(id) => id,
    };
    faces
        .iter()
        .map(|f| match f.grade {
            Grade::Seed => people
                .assign(&f.signature, Grade::Seed)
                .map_or(Placed::Nowhere, |a| Placed::Seed(key(a))),
            Grade::Attach => people
                .closest(&f.signature)
                .map_or(Placed::Nowhere, |(a, s)| Placed::Attach(key(a), s)),
        })
        .collect()
}

/// People the app would list: those in at least two photos.
fn listed(faces: &[Face], groups: &[Option<i64>]) -> usize {
    let mut photos: HashMap<i64, HashSet<PhotoId>> = HashMap::new();
    for (f, g) in faces.iter().zip(groups) {
        if let Some(g) = g {
            photos.entry(*g).or_default().insert(f.photo);
        }
    }
    photos.values().filter(|p| p.len() >= 2).count()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use picturesque_app::ports::catalog::{AnalyzerId, PhotoCatalog};
    use picturesque_app::ports::people::{GroupedFace, GroupedPhoto, PeopleStore, Pin};
    use picturesque_core::hash::ContentHash;
    use picturesque_core::media::MediaFormat;
    use picturesque_core::photo::{Asset, NewPhoto, PhotoAssets};
    use serde_json::json;

    use super::*;

    const FACES: AnalyzerId = FaceAnalyzer::ID;
    const RECT: FaceRect = FaceRect {
        x: 0.1,
        y: 0.2,
        width: 0.2,
        height: 0.2,
    };

    fn photo(c: &SqliteCatalog, n: u8, deg: f32) -> PhotoId {
        let id = c
            .insert_photo(&NewPhoto {
                metadata: Default::default(),
                assets: PhotoAssets::new(vec![Asset {
                    format: MediaFormat::Jpeg,
                    path: PathBuf::from(format!("{n}.jpg")),
                    size: 1,
                    hash: ContentHash::from_bytes([n; 32]),
                }])
                .unwrap(),
            })
            .unwrap();
        let r = deg.to_radians();
        let result = json!({
            "faces": [{"x": RECT.x, "y": RECT.y, "width": RECT.width, "height": RECT.height,
                       "score": 0.9, "eyes_closed": false, "eye_openness": 0.3, "yaw": 0.0,
                       "sharpness": 0.5}],
            "signatures": [[r.cos(), r.sin(), 0.0, 0.0]],
        });
        c.store_analysis(id, FACES, &result).unwrap();
        id
    }

    #[test]
    fn reports_a_grid_from_a_copy_of_the_catalog() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        {
            let c = SqliteCatalog::open(&path).unwrap();
            // Ana in two photos 50° apart, Bo far from both.
            let photos: Vec<PhotoId> = [(1, 0.0), (2, 50.0), (3, 180.0)]
                .iter()
                .map(|(n, d)| photo(&c, *n, *d))
                .collect();
            let grouped: Vec<GroupedPhoto> = photos
                .iter()
                .enumerate()
                .map(|(k, p)| GroupedPhoto {
                    photo: *p,
                    stamp: "s".into(),
                    faces: vec![GroupedFace {
                        face: 0,
                        person: Assignment::New(k.min(1)),
                        seed: true,
                    }],
                })
                .collect();
            let ids = c.record_people(1, &grouped).unwrap();
            let (ana, bo) = (ids[0], ids[1]);
            c.set_person_name(ana, Some("Ana")).unwrap();
            c.set_person_name(bo, Some("Bo")).unwrap();
            let pin = |photo, person| Pin {
                photo,
                person,
                rect: RECT,
            };
            c.add_pins(&[pin(photos[0], ana), pin(photos[1], ana), pin(photos[2], bo)])
                .unwrap();
        }
        let before = std::fs::read(&path).unwrap();
        let r = report(&path);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            before,
            "the catalog is unchanged"
        );
        assert_eq!(
            (r.faces, r.photos, r.pinned, r.people, r.named),
            (3, 3, 3, 2, 2)
        );
        assert_eq!(r.rows.len(), JOIN.len() * ATTACH.len());
        // cos(50°) = 0.64: Ana stays one person at every join threshold.
        assert!(
            r.rows
                .iter()
                .all(|row| row.split == 0.0 && row.joined == 0.0)
        );
        assert!(r.rows.iter().all(|row| row.people == 1));
    }
}
