//! People across the library: face signatures grouped by who they show
//! (ADR-0021).
//!
//! Faces are assigned one at a time, in a fixed order, to the person whose
//! mean signature (centroid) they resemble most. Comparing with a centroid
//! instead of with single faces keeps a chain of look-alikes from joining
//! everyone into one person. Assignment is online, so new photos are added
//! without regrouping the library, and the same faces in the same order
//! always give the same people.

/// A face at least this alike to a person's centroid joins them, when it is
/// a good view of a face ([`Grade::Seed`]).
pub const PERSON_JOIN: f32 = 0.45;
/// A weaker view of a face ([`Grade::Attach`]) joins a person only from
/// this similarity on.
pub const PERSON_ATTACH: f32 = 0.55;
/// A seed face is at least this large: its longer side as a fraction of the
/// photo's matching side (about 64 pixels of the 1024-pixel analysis image).
pub const SEED_MIN_SIDE: f32 = 0.0625;
/// A seed face is found with at least this confidence.
pub const SEED_MIN_SCORE: f32 = 0.7;
/// A seed face is turned at most this far from the camera, when known.
pub const SEED_MAX_YAW: f32 = 40.0;
/// Revision of the grouping rules; a change regroups the whole library.
pub const PEOPLE_REVISION: u32 = 1;

mod pins;
pub use pins::{FaceRect, PIN_MIN_IOU, iou, match_pins};

/// How much a face may shape the people it is grouped into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    /// A large, sharp-enough, frontal face: it may start a person and moves
    /// the centroid of the person it joins.
    Seed,
    /// Any other face with a signature: it may only join a person it is
    /// clearly alike, and leaves the centroid as it is.
    Attach,
}

/// The grade of a face from its size (longer side as a fraction of the
/// photo), detector confidence and head turn.
pub fn qualify(side: f32, score: f32, yaw: Option<f32>) -> Grade {
    let frontal = yaw.is_none_or(|y| y.abs() <= SEED_MAX_YAW);
    if side >= SEED_MIN_SIDE && score >= SEED_MIN_SCORE && frontal {
        Grade::Seed
    } else {
        Grade::Attach
    }
}

/// Where a face went: to a person known before, or to a person started in
/// this run (numbered from 0 in order of creation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assignment {
    Existing(i64),
    New(usize),
}

/// The people known so far, each as the sum of its seed signatures.
#[derive(Debug, Clone, Default)]
pub struct People {
    /// Person key and the sum of its seed faces' unit signatures, sorted by
    /// key (known people first, then new ones in creation order).
    people: Vec<(Key, Vec<f32>)>,
    created: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Existing(i64),
    New(usize),
}

impl People {
    /// The people of earlier runs, from their seed faces. `members` must be
    /// in the order the faces were assigned (photo, then face) so the sums,
    /// and with them later results, do not depend on storage order.
    pub fn from_members<'a>(members: impl IntoIterator<Item = (i64, &'a [f32])>) -> Self {
        let mut people: Vec<(Key, Vec<f32>)> = Vec::new();
        for (id, signature) in members {
            let Some(unit) = unit(signature) else {
                continue;
            };
            match people.binary_search_by(|(k, _)| k.cmp(&Key::Existing(id))) {
                Ok(i) => add(&mut people[i].1, &unit),
                Err(i) => people.insert(i, (Key::Existing(id), unit)),
            }
        }
        Self { people, created: 0 }
    }

    /// Gives the people started since the last call their stored ids:
    /// `ids[k]` for `Assignment::New(k)`. Ids must be larger than every
    /// known id (they are handed out in increasing order), which keeps the
    /// people sorted.
    pub fn confirm(&mut self, ids: &[i64]) {
        for (key, _) in &mut self.people {
            if let Key::New(k) = *key
                && let Some(id) = ids.get(k)
            {
                *key = Key::Existing(*id);
            }
        }
        self.people.sort_by_key(|(k, _)| *k);
        self.created = 0;
    }

    /// Number of people known.
    pub fn len(&self) -> usize {
        self.people.len()
    }

    /// Whether no person is known yet.
    pub fn is_empty(&self) -> bool {
        self.people.is_empty()
    }

    /// The person of one face, or `None` when an attach face is like no
    /// one. A seed face that is like no one starts a person. Ties go to the
    /// lowest key, so results do not depend on floating-point noise in the
    /// order of people.
    pub fn assign(&mut self, signature: &[f32], grade: Grade) -> Option<Assignment> {
        let unit = unit(signature)?;
        let mut best: Option<(usize, f32)> = None;
        for (i, (_, sum)) in self.people.iter().enumerate() {
            let Some(similarity) = similarity(sum, &unit) else {
                continue;
            };
            if best.is_none_or(|(_, b)| similarity > b) {
                best = Some((i, similarity));
            }
        }
        let threshold = match grade {
            Grade::Seed => PERSON_JOIN,
            Grade::Attach => PERSON_ATTACH,
        };
        match best {
            Some((i, s)) if s >= threshold => {
                if grade == Grade::Seed {
                    add(&mut self.people[i].1, &unit);
                }
                Some(match self.people[i].0 {
                    Key::Existing(id) => Assignment::Existing(id),
                    Key::New(k) => Assignment::New(k),
                })
            }
            _ if grade == Grade::Seed => {
                let k = self.created;
                self.created += 1;
                self.people.push((Key::New(k), unit));
                Some(Assignment::New(k))
            }
            _ => None,
        }
    }
}

/// The signature scaled to unit length; `None` without length.
fn unit(v: &[f32]) -> Option<Vec<f32>> {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    (norm > f32::EPSILON && norm.is_finite()).then(|| v.iter().map(|x| x / norm).collect())
}

fn add(sum: &mut [f32], v: &[f32]) {
    for (s, x) in sum.iter_mut().zip(v) {
        *s += x;
    }
}

/// Cosine similarity of a centroid sum and a unit vector.
fn similarity(sum: &[f32], unit: &[f32]) -> Option<f32> {
    if sum.len() != unit.len() {
        return None;
    }
    let norm = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
    (norm > f32::EPSILON).then(|| sum.iter().zip(unit).map(|(s, u)| s * u).sum::<f32>() / norm)
}

#[cfg(test)]
mod tests {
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
            (0.1, 0.9, Some(45.0), Grade::Attach),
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
    fn ties_choose_the_lowest_key() {
        let mut people =
            People::from_members([(7, at(10.0).as_slice()), (3, at(-10.0).as_slice())]);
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
}
