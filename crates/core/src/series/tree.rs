//! The series hierarchy: time group, subject branch, pose, view angle and
//! camera settings. The last level, a [`Leaf`], is what the best photo is
//! ranked within.

use std::collections::{BTreeMap, HashMap};

use super::exposure::{settings_key, settings_tag};
use super::group::{GroupSettings, group_photos};
use super::identity::{SAME_PERSON, cluster_people};
use super::pose::{PoseSig, cluster_poses};
use super::subject::Subject;
use super::view::{look_views, person_views};
use super::{SeriesEdit, SeriesInput};
use crate::metadata::{Exposure, GeoPoint};
use crate::photo::PhotoId;

/// Everything the hierarchy knows about a photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesFacts<'a> {
    pub input: SeriesInput<'a>,
    pub gps: Option<GeoPoint>,
    pub exposure: Exposure,
    pub subject: Subject,
    /// The main person's pose, once analyzed.
    pub pose: Option<PoseSig>,
    /// Head turn of the main person in degrees (0 faces the camera,
    /// negative looks to the subject's left), once known.
    pub yaw: Option<f32>,
    /// Signature of the main person's face, once known.
    pub face: Option<&'a [f32]>,
}

/// Where corrections apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EditLevel {
    /// The boundary of a time group.
    Group,
    /// The boundary of a pose within a subject.
    Pose,
}

impl EditLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Pose => "pose",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "group" => Some(Self::Group),
            "pose" => Some(Self::Pose),
            _ => None,
        }
    }
}

/// The user's corrections, by level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edits {
    pub group: HashMap<PhotoId, SeriesEdit>,
    pub pose: HashMap<PhotoId, SeriesEdit>,
}

impl Edits {
    pub fn set(&mut self, level: EditLevel, id: PhotoId, edit: SeriesEdit) {
        match level {
            EditLevel::Group => self.group.insert(id, edit),
            EditLevel::Pose => self.pose.insert(id, edit),
        };
    }
}

/// Limits of every level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HierarchySettings {
    pub group: GroupSettings,
    /// Most degrees of mean joint-angle difference within one pose.
    pub pose_max_deg: f32,
    /// Largest head-turn gap within one view.
    pub view_max_yaw_deg: f32,
    /// Most perceptual-hash bits within one view of a scene.
    pub max_distance: u32,
    /// Least face similarity (cosine) of one person.
    pub same_person: f32,
}

impl Default for HierarchySettings {
    fn default() -> Self {
        Self {
            group: GroupSettings::default(),
            pose_max_deg: 25.0,
            view_max_yaw_deg: 30.0,
            max_distance: 16,
            same_person: SAME_PERSON,
        }
    }
}

/// Photos of one subject, pose, view and camera settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    /// The first member's id.
    pub id: PhotoId,
    pub subject: Subject,
    /// 1-based, per group; `None` for subjects without poses.
    pub pose: Option<u32>,
    /// 1-based within the pose.
    pub view: u32,
    /// For example `45mm f/4 1/250`; empty without EXIF settings.
    pub tag: String,
    /// In capture order.
    pub members: Vec<PhotoId>,
}

/// The photos of one subject, and for people one person, within a time
/// group; `id` is its first photo's id.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: PhotoId,
    /// Ordered by pose, view, settings.
    pub leaves: Vec<Leaf>,
}

impl Group {
    /// All photos of the group in hierarchy order.
    pub fn photos(&self) -> impl Iterator<Item = PhotoId> + '_ {
        self.leaves.iter().flat_map(|l| l.members.iter().copied())
    }
}

/// Builds the hierarchy. Photos of a time group are split by subject, and
/// the people among them by person, so a group never mixes people, nor
/// people with scenes. Groups are ordered by their first photo. The result
/// does not depend on the order of `photos`.
pub fn build_tree(
    photos: &[SeriesFacts<'_>],
    edits: &Edits,
    settings: HierarchySettings,
) -> Vec<Group> {
    let mut branches: Vec<Vec<&SeriesFacts>> = group_photos(photos, &edits.group, settings.group)
        .iter()
        .flat_map(|members| split_branches(members, settings))
        .collect();
    branches.sort_by_key(|b| (b[0].input.captured, b[0].input.id));
    branches
        .iter()
        .map(|members| Group {
            id: members[0].input.id,
            leaves: group_leaves(members, edits, settings),
        })
        .collect()
}

/// A time group's photos by subject and, for people, by person; each in
/// capture order.
fn split_branches<'a, 'b>(
    members: &[&'b SeriesFacts<'a>],
    settings: HierarchySettings,
) -> Vec<Vec<&'b SeriesFacts<'a>>> {
    let mut subjects: Vec<Subject> = Vec::new();
    for p in members {
        if !subjects.contains(&p.subject) {
            subjects.push(p.subject);
        }
    }
    let mut branches = Vec::new();
    for subject in subjects {
        let branch: Vec<&SeriesFacts> = members
            .iter()
            .copied()
            .filter(|p| p.subject == subject)
            .collect();
        if subject != Subject::Person {
            branches.push(branch);
            continue;
        }
        let person = cluster_people(&branch, settings.same_person);
        for n in 0..=person.iter().copied().max().unwrap_or(0) {
            branches.push(
                branch
                    .iter()
                    .zip(&person)
                    .filter(|&(_, &c)| c == n)
                    .map(|(p, _)| *p)
                    .collect(),
            );
        }
    }
    branches
}

/// The leaves of a branch: photos of one subject (and person).
fn group_leaves(
    branch: &[&SeriesFacts<'_>],
    edits: &Edits,
    settings: HierarchySettings,
) -> Vec<Leaf> {
    let subject = branch[0].subject;
    let mut leaves = Vec::new();
    let poses = cluster_poses(subject, branch, &edits.pose, settings.pose_max_deg);
    for pose in 0..=poses.iter().copied().max().unwrap_or(0) {
        let in_pose: Vec<&SeriesFacts> = branch
            .iter()
            .zip(&poses)
            .filter(|&(_, &c)| c == pose)
            .map(|(p, _)| *p)
            .collect();
        let views = match subject {
            Subject::Person => person_views(&in_pose, settings.view_max_yaw_deg),
            Subject::Animal => vec![0; in_pose.len()],
            Subject::Other => look_views(&in_pose, settings.max_distance, &edits.group),
        };
        for view in 0..=views.iter().copied().max().unwrap_or(0) {
            let mut by_settings: BTreeMap<_, Vec<&SeriesFacts>> = BTreeMap::new();
            for (p, _) in in_pose.iter().zip(&views).filter(|&(_, &v)| v == view) {
                by_settings
                    .entry(settings_key(&p.exposure))
                    .or_default()
                    .push(p);
            }
            for shots in by_settings.into_values() {
                leaves.push(Leaf {
                    id: shots[0].input.id,
                    subject,
                    pose: subject.has_pose().then_some(pose as u32 + 1),
                    view: view as u32 + 1,
                    tag: settings_tag(&shots[0].exposure),
                    members: shots.iter().map(|p| p.input.id).collect(),
                });
            }
        }
    }
    leaves
}

#[cfg(test)]
pub(crate) mod test_support {
    use chrono::NaiveDate;

    use super::*;
    use crate::similarity::{Hash64, Signature};

    pub fn facts_at(id: i64, seconds: i64) -> SeriesFacts<'static> {
        let start = NaiveDate::from_ymd_opt(2026, 10, 12)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        SeriesFacts {
            input: SeriesInput {
                id: PhotoId(id),
                captured: Some(start + chrono::Duration::seconds(seconds)),
                signature: None,
                embedding: None,
            },
            gps: None,
            exposure: Exposure::default(),
            subject: Subject::Other,
            pose: None,
            yaw: None,
            face: None,
        }
    }

    /// Gives the photo a hash `bits` bits away from scene `scene`.
    pub fn with_look<'a>(mut f: SeriesFacts<'a>, scene: u64, bits: u32) -> SeriesFacts<'a> {
        let base = scene.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let flip = if bits == 0 {
            0
        } else {
            u64::MAX >> (64 - bits)
        };
        f.input.signature = Some(Signature {
            phash: Hash64(base ^ flip),
        });
        f
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::metadata::ExposureTime;
    use crate::series::pose::JOINTS;

    fn shot(
        id: i64,
        seconds: i64,
        subject: Subject,
        focal: f32,
        shutter: u32,
    ) -> SeriesFacts<'static> {
        let mut f = facts_at(id, seconds);
        f.subject = subject;
        f.exposure = Exposure {
            iso: Some(100),
            f_number: Some(4.0),
            exposure_time: Some(ExposureTime {
                numerator: 1,
                denominator: shutter,
            }),
            focal_length_mm: Some(focal),
        };
        f
    }

    fn posed(mut f: SeriesFacts<'static>, angle: f32) -> SeriesFacts<'static> {
        f.pose = Some(PoseSig {
            angles: [Some(angle); JOINTS],
        });
        f
    }

    type LeafShape<'a> = (Option<u32>, u32, &'a str, Vec<i64>);

    fn shape(groups: &[Group]) -> Vec<Vec<LeafShape<'_>>> {
        groups
            .iter()
            .map(|g| {
                g.leaves
                    .iter()
                    .map(|l| {
                        (
                            l.pose,
                            l.view,
                            l.tag.as_str(),
                            l.members.iter().map(|m| m.0).collect(),
                        )
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_shoot_splits_by_pose_then_camera_settings() {
        let p = Subject::Person;
        let photos = [
            posed(shot(1, 0, p, 45.0, 250), 90.0),
            posed(shot(2, 10, p, 45.0, 250), 95.0),
            // Same pose, wider lens.
            posed(shot(3, 20, p, 17.0, 600), 92.0),
            // New pose.
            posed(shot(4, 40, p, 45.0, 250), 150.0),
            posed(shot(5, 50, p, 45.0, 250), 148.0),
        ];
        let tree = build_tree(&photos, &Edits::default(), HierarchySettings::default());
        assert_eq!(
            shape(&tree),
            [vec![
                (Some(1), 1, "17mm f/4 1/600", vec![3]),
                (Some(1), 1, "45mm f/4 1/250", vec![1, 2]),
                (Some(2), 1, "45mm f/4 1/250", vec![4, 5]),
            ]]
        );
        assert_eq!(tree[0].id, PhotoId(1));
    }

    #[test]
    fn non_person_subjects_have_no_pose_level() {
        let photos = [
            with_look(shot(1, 0, Subject::Other, 24.0, 500), 1, 0),
            with_look(shot(2, 5, Subject::Other, 24.0, 500), 1, 2),
            with_look(shot(3, 9, Subject::Other, 24.0, 500), 2, 0),
        ];
        let tree = build_tree(&photos, &Edits::default(), HierarchySettings::default());
        assert_eq!(
            shape(&tree),
            [vec![
                (None, 1, "24mm f/4 1/500", vec![1, 2]),
                (None, 2, "24mm f/4 1/500", vec![3]),
            ]]
        );
    }

    #[test]
    fn a_time_group_is_split_by_subject_in_order_of_appearance() {
        let photos = [
            shot(1, 0, Subject::Other, 24.0, 500),
            posed(shot(2, 10, Subject::Person, 50.0, 250), 90.0),
            shot(3, 20, Subject::Other, 24.0, 500),
            posed(shot(4, 30, Subject::Person, 50.0, 250), 91.0),
        ];
        let tree = build_tree(&photos, &Edits::default(), HierarchySettings::default());
        let groups: Vec<_> = tree
            .iter()
            .map(|g| {
                (
                    g.leaves[0].subject,
                    g.photos().map(|p| p.0).collect::<Vec<_>>(),
                )
            })
            .collect();
        assert_eq!(
            groups,
            [(Subject::Other, vec![1, 3]), (Subject::Person, vec![2, 4])]
        );
        assert_eq!(tree[1].id, PhotoId(2));
    }

    #[test]
    fn two_people_in_the_same_pose_are_two_groups() {
        const A: [f32; 2] = [1.0, 0.0];
        const B: [f32; 2] = [0.0, 1.0];
        let person = |id, s, face: &'static [f32]| {
            let mut f = posed(shot(id, s, Subject::Person, 50.0, 250), 90.0);
            f.face = Some(face);
            f
        };
        let photos = [
            person(1, 0, &A),
            person(2, 10, &B),
            person(3, 20, &A),
            person(4, 30, &B),
            // No face found: stays with the photo before it.
            posed(shot(5, 40, Subject::Person, 50.0, 250), 90.0),
        ];
        let tree = build_tree(&photos, &Edits::default(), HierarchySettings::default());
        let groups: Vec<Vec<i64>> = tree
            .iter()
            .map(|g| g.photos().map(|p| p.0).collect())
            .collect();
        assert_eq!(groups, [vec![1, 3], vec![2, 4, 5]]);
        assert!(tree.iter().all(|g| g.leaves[0].pose == Some(1)));
    }

    #[test]
    fn pose_edits_split_and_join_and_do_not_touch_other_subjects() {
        let p = Subject::Person;
        let photos = [
            posed(shot(1, 0, p, 50.0, 250), 90.0),
            posed(shot(2, 10, p, 50.0, 250), 91.0),
            posed(shot(3, 20, p, 50.0, 250), 92.0),
            posed(shot(4, 30, p, 50.0, 250), 170.0),
        ];
        let mut edits = Edits::default();
        edits.set(EditLevel::Pose, PhotoId(3), SeriesEdit::Split);
        edits.set(EditLevel::Pose, PhotoId(4), SeriesEdit::Join);
        let tree = build_tree(&photos, &edits, HierarchySettings::default());
        let members: Vec<_> = tree[0]
            .leaves
            .iter()
            .map(|l| l.members.iter().map(|m| m.0).collect::<Vec<_>>())
            .collect();
        assert_eq!(members, [vec![1, 2], vec![3, 4]]);

        let others = [
            shot(1, 0, Subject::Other, 24.0, 500),
            shot(2, 5, Subject::Other, 24.0, 500),
        ];
        let mut edits = Edits::default();
        edits.set(EditLevel::Pose, PhotoId(2), SeriesEdit::Split);
        let tree = build_tree(&others, &edits, HierarchySettings::default());
        assert_eq!(tree[0].leaves.len(), 1);
    }

    #[test]
    fn the_result_does_not_depend_on_input_order() {
        let p = Subject::Person;
        let mut photos = vec![
            posed(shot(1, 0, p, 45.0, 250), 90.0),
            posed(shot(2, 10, p, 17.0, 600), 92.0),
            posed(shot(3, 20, p, 45.0, 250), 150.0),
        ];
        let forward = build_tree(&photos, &Edits::default(), HierarchySettings::default());
        photos.reverse();
        let backward = build_tree(&photos, &Edits::default(), HierarchySettings::default());
        assert_eq!(forward, backward);
    }

    #[test]
    fn photos_that_cannot_be_compared_stay_in_the_pose_before_them() {
        let p = Subject::Person;
        let photos = [
            posed(shot(1, 0, p, 50.0, 250), 90.0),
            shot(2, 10, p, 50.0, 250), // person not analyzed yet
            posed(shot(3, 20, p, 50.0, 250), 92.0),
        ];
        let tree = build_tree(&photos, &Edits::default(), HierarchySettings::default());
        assert_eq!(tree[0].leaves.len(), 1);
        assert_eq!(tree[0].leaves[0].members.len(), 3);
    }
}

/// Performance budget (#314): a long time group of people, as at an event
/// shot without a pause.
#[cfg(test)]
mod budget {
    use super::test_support::facts_at;
    use super::*;

    #[test]
    fn a_thousand_photo_group_of_people_builds_quickly() {
        const PHOTOS: usize = 1_000;
        // Twelve people with unrelated faces, each varying a little from
        // photo to photo.
        let signatures: Vec<Vec<f32>> = (0..PHOTOS)
            .map(|i| {
                let person = i % 12;
                (0..128)
                    .map(|k| {
                        let own = if k / 10 == person { 1.0 } else { 0.0 };
                        own + ((i * 7 + k * 13) % 17) as f32 * 0.002
                    })
                    .collect()
            })
            .collect();
        let photos: Vec<SeriesFacts<'_>> = signatures
            .iter()
            .enumerate()
            .map(|(i, face)| SeriesFacts {
                subject: Subject::Person,
                face: Some(face.as_slice()),
                ..facts_at(i as i64 + 1, i as i64 * 2)
            })
            .collect();
        // Best of three runs: shared CI machines pause processes at random.
        let elapsed = (0..3)
            .map(|_| {
                let start = std::time::Instant::now();
                let groups = build_tree(&photos, &Edits::default(), HierarchySettings::default());
                assert_eq!(groups.len(), 12);
                start.elapsed()
            })
            .min()
            .unwrap_or_default();
        // People are clustered by comparing faces pairwise, so time grows
        // with the square of the group. Unoptimized on a laptop this takes
        // about 0.75 s (5,000 photos optimized: 0.66 s, 2.1 s before
        // signatures were normalized once and known pairs skipped). The
        // budget catches large regressions, not noise.
        assert!(elapsed.as_secs_f32() < 4.0, "{elapsed:?}");
    }
}
