//! Who is in a person's photos: photos whose main faces look alike belong
//! to one person.

use super::tree::SeriesFacts;
use super::view::carry_forward;

/// Cosine similarity of two face signatures above which they are one
/// person. This is the threshold OpenCV documents for SFace.
pub const SAME_PERSON: f32 = 0.363;

/// Cosine similarity of two signatures; `None` when they differ in length
/// or one has no length.
pub fn face_similarity(a: &[f32], b: &[f32]) -> Option<f32> {
    if a.len() != b.len() {
        return None;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    let (na, nb) = (norm(a), norm(b));
    (na > f32::EPSILON && nb > f32::EPSILON).then(|| dot / (na * nb))
}

/// The person of each of `members` (photos of the people branch, in
/// capture order) as a number by first appearance. Two photos are one
/// person when their faces are at least `min_similarity` alike, directly or
/// through a chain of photos (the same face turned and lit differently is
/// often far from its own other extreme). A photo without a face signature
/// stays with the photo before it.
pub fn cluster_people(members: &[&SeriesFacts<'_>], min_similarity: f32) -> Vec<usize> {
    let mut root: Vec<usize> = (0..members.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    // Unit-length signatures, so similarity is one dot product; `None`
    // without a usable signature.
    let units: Vec<Option<Vec<f32>>> = members
        .iter()
        .map(|m| {
            let face = m.face?;
            let norm = face.iter().map(|x| x * x).sum::<f32>().sqrt();
            (norm > f32::EPSILON).then(|| face.iter().map(|x| x / norm).collect())
        })
        .collect();
    for i in 0..members.len() {
        let Some(a) = &units[i] else { continue };
        for (j, b) in units.iter().enumerate().take(i) {
            let Some(b) = b else { continue };
            let (ri, rj) = (find(&mut root, i), find(&mut root, j));
            // Already one person (through other photos): nothing to learn.
            if ri == rj || a.len() != b.len() {
                continue;
            }
            let similarity: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
            if similarity >= min_similarity {
                // The earlier photo's root wins, so numbering follows time.
                root[ri.max(rj)] = ri.min(rj);
            }
        }
    }
    let mut numbers: Vec<usize> = Vec::new(); // root of each person
    let person_of: Vec<Option<usize>> = (0..members.len())
        .map(|i| {
            members[i].face?;
            let r = find(&mut root, i);
            Some(numbers.iter().position(|&n| n == r).unwrap_or_else(|| {
                numbers.push(r);
                numbers.len() - 1
            }))
        })
        .collect();
    carry_forward(&person_of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::series::tree::test_support::facts_at;

    fn people(faces: &[Option<&[f32]>]) -> Vec<usize> {
        let photos: Vec<_> = faces
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let mut p = facts_at(i as i64 + 1, i as i64 * 10);
                p.face = *f;
                p
            })
            .collect();
        let refs: Vec<_> = photos.iter().collect();
        cluster_people(&refs, SAME_PERSON)
    }

    #[test]
    fn similarity_is_the_cosine() {
        assert_eq!(face_similarity(&[1.0, 0.0], &[2.0, 0.0]), Some(1.0));
        assert_eq!(face_similarity(&[1.0, 0.0], &[0.0, 1.0]), Some(0.0));
        assert_eq!(face_similarity(&[1.0], &[1.0, 0.0]), None);
        assert_eq!(face_similarity(&[0.0, 0.0], &[1.0, 0.0]), None);
    }

    #[test]
    fn different_faces_are_different_people_numbered_by_appearance() {
        let (a, b) = ([1.0, 0.0], [0.0, 1.0]);
        let a2 = [0.9, 0.1];
        assert_eq!(
            people(&[Some(&a), Some(&b), Some(&a2), Some(&b)]),
            [0, 1, 0, 1]
        );
    }

    #[test]
    fn a_chain_of_alike_faces_is_one_person() {
        // 1 ~ 2 and 2 ~ 3, though 1 and 3 are far apart.
        let (a, b, c) = ([1.0, 0.0], [0.7, 0.7], [0.0, 1.0]);
        assert_eq!(people(&[Some(&a), Some(&c), Some(&b)]), [0, 0, 0]);
    }

    #[test]
    fn photos_without_a_face_stay_with_the_photo_before() {
        let (a, b) = ([1.0, 0.0], [0.0, 1.0]);
        assert_eq!(
            people(&[None, Some(&a), None, Some(&b), None]),
            [0, 0, 0, 1, 1]
        );
        assert_eq!(people(&[None, None]), [0, 0]);
    }
}
