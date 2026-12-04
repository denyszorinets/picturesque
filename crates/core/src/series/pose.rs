//! A body pose as joint angles, which do not change with framing or zoom,
//! and clustering of a subject's photos into poses.

use std::collections::HashMap;

use super::SeriesEdit;
use super::subject::Subject;
use super::tree::SeriesFacts;
use crate::photo::PhotoId;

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

impl PoseSig {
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
