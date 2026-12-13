//! A body pose as joint angles, which do not change with framing or zoom,
//! and clustering of a subject's photos into poses.

use std::collections::HashMap;

use super::SeriesEdit;
use super::subject::Subject;
use super::tree::SeriesFacts;
use crate::photo::PhotoId;
use crate::pose::{KEYPOINTS, Keypoint};

/// Animals have no keypoints yet: their poses are clusters of photos whose
/// embeddings are at least this similar.
pub const ANIMAL_POSE_SIMILARITY: f32 = 0.92;

/// How many of a pose's latest photos a new photo is compared with.
const LOOKBACK: usize = 3;

/// Joints in a signature: elbows, shoulders, hips and knees (left and
/// right), then the torso tilt.
pub const JOINTS: usize = 9;
/// Poses sharing fewer joints than this are not compared.
pub const MIN_SHARED_JOINTS: usize = 4;

/// Angles in degrees; `None` where the joint was not visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoseSig {
    pub angles: [Option<f32>; JOINTS],
}

/// COCO keypoint indexes.
const L_SHOULDER: usize = 5;
const R_SHOULDER: usize = 6;
const L_ELBOW: usize = 7;
const R_ELBOW: usize = 8;
const L_WRIST: usize = 9;
const R_WRIST: usize = 10;
const L_HIP: usize = 11;
const R_HIP: usize = 12;
const L_KNEE: usize = 13;
const R_KNEE: usize = 14;
const L_ANKLE: usize = 15;
const R_ANKLE: usize = 16;

/// The angle at `vertex` between the lines to `a` and `b`, 0–180 degrees;
/// `None` unless all three keypoints are seen.
fn angle_at(k: &[Keypoint; KEYPOINTS], a: usize, vertex: usize, b: usize) -> Option<f32> {
    let (a, v, b) = (k[a], k[vertex], k[b]);
    if !(a.seen() && v.seen() && b.seen()) {
        return None;
    }
    let (ux, uy, wx, wy) = (a.x - v.x, a.y - v.y, b.x - v.x, b.y - v.y);
    let lengths = ux.hypot(uy) * wx.hypot(wy);
    (lengths > f32::EPSILON).then(|| {
        ((ux * wx + uy * wy) / lengths)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    })
}

/// The midpoint of two keypoints, if both are seen.
fn middle(k: &[Keypoint; KEYPOINTS], a: usize, b: usize) -> Option<(f32, f32)> {
    (k[a].seen() && k[b].seen()).then(|| ((k[a].x + k[b].x) / 2.0, (k[a].y + k[b].y) / 2.0))
}

impl PoseSig {
    /// The pose of a person's keypoints: elbow, shoulder, hip and knee
    /// angles (left and right) and the torso's tilt from upright. `None`
    /// when too few joints can be measured to compare.
    pub fn from_keypoints(k: &[Keypoint; KEYPOINTS]) -> Option<Self> {
        let torso = match (middle(k, L_SHOULDER, R_SHOULDER), middle(k, L_HIP, R_HIP)) {
            (Some(s), Some(h)) => Some((s.0 - h.0).atan2(h.1 - s.1).to_degrees()),
            _ => None,
        };
        let angles = [
            angle_at(k, L_SHOULDER, L_ELBOW, L_WRIST),
            angle_at(k, R_SHOULDER, R_ELBOW, R_WRIST),
            angle_at(k, L_ELBOW, L_SHOULDER, L_HIP),
            angle_at(k, R_ELBOW, R_SHOULDER, R_HIP),
            angle_at(k, L_SHOULDER, L_HIP, L_KNEE),
            angle_at(k, R_SHOULDER, R_HIP, R_KNEE),
            angle_at(k, L_HIP, L_KNEE, L_ANKLE),
            angle_at(k, R_HIP, R_KNEE, R_ANKLE),
            torso,
        ];
        let sig = Self { angles };
        (angles.iter().flatten().count() >= MIN_SHARED_JOINTS).then_some(sig)
    }

    /// Mean absolute angle difference over the joints visible in both, in
    /// degrees; `None` when too few are shared to compare.
    pub fn distance(&self, other: &Self) -> Option<f32> {
        let diffs: Vec<f32> = self
            .angles
            .iter()
            .zip(&other.angles)
            .filter_map(|(a, b)| Some((*a)? - (*b)?))
            .map(|d| {
                let d = d.abs() % 360.0;
                d.min(360.0 - d)
            })
            .collect();
        (diffs.len() >= MIN_SHARED_JOINTS).then(|| diffs.iter().sum::<f32>() / diffs.len() as f32)
    }
}

/// The pose of each of `members` (in capture order, all of one subject) as
/// a cluster number, numbered by first appearance. A photo joins the
/// closest cluster within the limit, else starts one; a photo that cannot
/// be compared stays with the photo before it. `Split`/`Join` edits force a
/// new cluster or the previous photo's cluster. Subjects without poses
/// are one cluster.
pub fn cluster_poses(
    subject: Subject,
    members: &[&SeriesFacts<'_>],
    edits: &HashMap<PhotoId, SeriesEdit>,
    max_deg: f32,
) -> Vec<usize> {
    match subject {
        Subject::Other => vec![0; members.len()],
        Subject::Person => cluster(members, edits, max_deg, |a, b| {
            a.pose.as_ref()?.distance(b.pose.as_ref()?)
        }),
        Subject::Animal => cluster(members, edits, 1.0 - ANIMAL_POSE_SIMILARITY, |a, b| {
            Some(1.0 - a.input.embedding?.similarity(b.input.embedding?))
        }),
    }
}

fn cluster(
    members: &[&SeriesFacts<'_>],
    edits: &HashMap<PhotoId, SeriesEdit>,
    limit: f32,
    distance: impl Fn(&SeriesFacts<'_>, &SeriesFacts<'_>) -> Option<f32>,
) -> Vec<usize> {
    let mut assigned: Vec<usize> = Vec::with_capacity(members.len());
    let mut clusters: Vec<Vec<usize>> = Vec::new(); // member indexes
    for (i, photo) in members.iter().enumerate() {
        let previous = assigned.last().copied();
        let chosen = match (edits.get(&photo.input.id), previous) {
            (Some(SeriesEdit::Split), _) | (None, None) => None,
            (Some(SeriesEdit::Join), Some(prev)) => Some(prev),
            (Some(SeriesEdit::Join), None) => None,
            (None, Some(prev)) => {
                let mut best: Option<(usize, f32)> = None;
                let mut comparable = false;
                for (c, cluster) in clusters.iter().enumerate() {
                    let nearest = cluster
                        .iter()
                        .rev()
                        .take(LOOKBACK)
                        .filter_map(|&m| distance(members[m], photo))
                        .min_by(f32::total_cmp);
                    if let Some(d) = nearest {
                        comparable = true;
                        if d <= limit && best.is_none_or(|(_, b)| d < b) {
                            best = Some((c, d));
                        }
                    }
                }
                if comparable {
                    best.map(|(c, _)| c)
                } else {
                    Some(prev)
                }
            }
        };
        let c = chosen.unwrap_or_else(|| {
            clusters.push(Vec::new());
            clusters.len() - 1
        });
        clusters[c].push(i);
        assigned.push(c);
    }
    assigned
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sig(angles: &[Option<f32>]) -> PoseSig {
        let mut a = [None; JOINTS];
        a[..angles.len()].copy_from_slice(angles);
        PoseSig { angles: a }
    }

    fn pose(points: &[(usize, f32, f32)]) -> [Keypoint; KEYPOINTS] {
        let mut k = [Keypoint::default(); KEYPOINTS];
        for &(i, x, y) in points {
            k[i] = Keypoint { x, y, score: 0.9 };
        }
        k
    }

    #[test]
    fn angles_from_keypoints() {
        // Standing, left arm straight down, right elbow bent at a right angle.
        let standing = pose(&[
            (L_SHOULDER, 40.0, 20.0),
            (R_SHOULDER, 60.0, 20.0),
            (L_ELBOW, 40.0, 50.0),
            (L_WRIST, 40.0, 80.0),
            (R_ELBOW, 60.0, 50.0),
            (R_WRIST, 90.0, 50.0),
            (L_HIP, 42.0, 80.0),
            (R_HIP, 58.0, 80.0),
        ]);
        let sig = PoseSig::from_keypoints(&standing).unwrap();
        let [left_elbow, right_elbow, left_shoulder, right_shoulder] =
            [0, 1, 2, 3].map(|i| sig.angles[i].unwrap());
        assert!((left_elbow - 180.0).abs() < 0.1);
        assert!((right_elbow - 90.0).abs() < 0.1);
        // The arm hangs along the torso: about 0 degrees at the shoulder.
        assert!(left_shoulder < 5.0 && right_shoulder < 5.0);
        // Upright torso; not visible joints stay unknown.
        assert!(sig.angles[8].unwrap().abs() < 0.1);
        assert_eq!(sig.angles[6], None);

        // Leaning to the right leaves the elbow angles alone.
        let mut leaning = standing;
        for k in &mut leaning[L_SHOULDER..=R_SHOULDER] {
            k.x += 40.0;
        }
        let leaning_sig = PoseSig::from_keypoints(&leaning).unwrap();
        assert!(leaning_sig.angles[8].unwrap() > 20.0);

        // Too little is seen to describe a pose.
        assert_eq!(PoseSig::from_keypoints(&pose(&[(0, 1.0, 1.0)])), None);
    }

    #[test]
    fn distance() {
        let full = |v: f32| sig(&[Some(v); JOINTS]);
        let cases = [
            (full(90.0), full(90.0), Some(0.0)),
            (full(90.0), full(110.0), Some(20.0)),
            // Angles wrap around.
            (full(350.0), full(10.0), Some(20.0)),
            // Only joints visible in both count.
            (sig(&[Some(0.0); 5]), full(30.0), Some(30.0)),
            (sig(&[Some(0.0); 3]), full(30.0), None),
            (sig(&[]), full(30.0), None),
        ];
        for (a, b, expected) in cases {
            assert_eq!(a.distance(&b), expected);
            assert_eq!(b.distance(&a), expected);
        }
    }
}
