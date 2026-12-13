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
/// A seed face is turned at most this far from the camera, when known: a
/// three-quarter view still identifies a person.
pub const SEED_MAX_YAW: f32 = 45.0;
/// Revision of the grouping rules; a change regroups the whole library.
/// 2: seeds up to 45° of yaw, measured from the 3D cheek line.
pub const PEOPLE_REVISION: u32 = 2;

pub mod eval;
mod pins;
pub use pins::{FaceRect, PIN_MIN_IOU, iou, match_pins};

/// The similarities at which faces join a person; tunable for evaluation
/// (`eval_people`), the app uses the default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    /// For seed faces.
    pub join: f32,
    /// For attach faces.
    pub attach: f32,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            join: PERSON_JOIN,
            attach: PERSON_ATTACH,
        }
    }
}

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
    thresholds: Thresholds,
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
        Self {
            people,
            created: 0,
            thresholds: Thresholds::default(),
        }
    }

    /// The same people, joined at other thresholds from now on.
    pub fn with_thresholds(mut self, thresholds: Thresholds) -> Self {
        self.thresholds = thresholds;
        self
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
        let threshold = match grade {
            Grade::Seed => self.thresholds.join,
            Grade::Attach => self.thresholds.attach,
        };
        match self.best(&unit) {
            Some((i, s)) if s >= threshold => {
                if grade == Grade::Seed {
                    add(&mut self.people[i].1, &unit);
                }
                Some(self.assignment(i))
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

    /// The person most alike to a face and how alike, without assigning
    /// it; `None` without people. For evaluating thresholds.
    pub fn closest(&self, signature: &[f32]) -> Option<(Assignment, f32)> {
        let (i, s) = self.best(&unit(signature)?)?;
        Some((self.assignment(i), s))
    }

    /// Index and similarity of the centroid most alike to a unit vector;
    /// ties go to the first, that is the lowest key.
    fn best(&self, unit: &[f32]) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for (i, (_, sum)) in self.people.iter().enumerate() {
            let Some(similarity) = similarity(sum, unit) else {
                continue;
            };
            if best.is_none_or(|(_, b)| similarity > b) {
                best = Some((i, similarity));
            }
        }
        best
    }

    fn assignment(&self, i: usize) -> Assignment {
        match self.people[i].0 {
            Key::Existing(id) => Assignment::Existing(id),
            Key::New(k) => Assignment::New(k),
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
mod tests;
