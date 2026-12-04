//! Body keypoints from the RTMO pose model (`docs/features/ai.rst`): the
//! model input, decoding its output and choosing the photo's main person.
//! RTMO is a one-stage detector: it finds every person and their 17 COCO
//! keypoints in one pass.

use crate::pixels::RgbImage;

/// Side of the square model input, in pixels.
pub const POSE_SIZE: u32 = 640;
/// Keypoints per person (COCO order: nose, eyes, ears, shoulders, elbows,
/// wrists, hips, knees, ankles; left before right).
pub const KEYPOINTS: usize = 17;

/// Detections below this score are dropped.
pub const MIN_PERSON_SCORE: f32 = 0.3;
/// A person must score at least this to be the photo's main person.
pub const MAIN_PERSON_SCORE: f32 = 0.5;
/// A keypoint counts as seen from this score.
pub const MIN_KEYPOINT_SCORE: f32 = 0.3;
/// The main person needs this many seen keypoints.
pub const MIN_SEEN_KEYPOINTS: usize = 6;
/// Padding value outside the scaled photo, as mmpose pads.
const PAD: f32 = 114.0;

/// A keypoint in image pixels with its score (0–1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Keypoint {
    pub x: f32,
    pub y: f32,
    pub score: f32,
}

impl Keypoint {
    pub fn seen(&self) -> bool {
        self.score >= MIN_KEYPOINT_SCORE
    }
}

/// A person the model found, in image pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub score: f32,
    /// Left, top, right, bottom.
    pub bbox: [f32; 4],
    pub keypoints: [Keypoint; KEYPOINTS],
}

impl Person {
    pub fn area(&self) -> f32 {
        (self.bbox[2] - self.bbox[0]).max(0.0) * (self.bbox[3] - self.bbox[1]).max(0.0)
    }

    pub fn seen_keypoints(&self) -> usize {
        self.keypoints.iter().filter(|k| k.seen()).count()
    }
}

/// The model input for `image`: scaled so its longest side is 640, padded
/// with gray to 640 × 640 at the bottom and right, RGB planes with values
/// 0–255 (the model normalizes inside). Also returns the scale from image
/// to input pixels.
pub fn pose_input(image: &RgbImage) -> (Vec<f32>, f32) {
    let longest = image.width().max(image.height()).max(1);
    let scale = POSE_SIZE as f32 / longest as f32;
    let w = ((image.width() as f32 * scale).round() as u32).clamp(1, POSE_SIZE);
    let h = ((image.height() as f32 * scale).round() as u32).clamp(1, POSE_SIZE);
    let scaled = image.resize_area(w, h);
    let size = POSE_SIZE as usize;
    let plane = size * size;
    let mut out = vec![PAD; 3 * plane];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let [r, g, b] = scaled.pixel(x as u32, y as u32);
            let i = y * size + x;
            out[i] = f32::from(r);
            out[plane + i] = f32::from(g);
            out[2 * plane + i] = f32::from(b);
        }
    }
    (out, scale)
}

/// The people in the model's output, best first, in pixels of the image
/// `pose_input` was given (`scale` from it). `dets` holds `[left, top,
/// right, bottom, score]` per candidate and `keypoints` `[x, y, score]` for
/// each of the 17 keypoints.
pub fn decode_people(dets: &[f32], keypoints: &[f32], scale: f32) -> Vec<Person> {
    let mut people: Vec<Person> = dets
        .as_chunks::<5>()
        .0
        .iter()
        .zip(keypoints.as_chunks::<{ KEYPOINTS * 3 }>().0)
        .filter(|(d, _)| d[4].is_finite() && d[4] >= MIN_PERSON_SCORE)
        .map(|(d, k)| {
            let mut points = [Keypoint::default(); KEYPOINTS];
            for (point, v) in points.iter_mut().zip(k.as_chunks::<3>().0) {
                *point = Keypoint {
                    x: v[0] / scale,
                    y: v[1] / scale,
                    score: v[2],
                };
            }
            Person {
                score: d[4],
                bbox: [d[0] / scale, d[1] / scale, d[2] / scale, d[3] / scale],
                keypoints: points,
            }
        })
        .collect();
    people.sort_by(|a, b| b.score.total_cmp(&a.score));
    people
}

/// The photo's main person: the largest one that is confidently detected
/// and has enough keypoints seen.
pub fn main_person(people: &[Person]) -> Option<&Person> {
    people
        .iter()
        .filter(|p| p.score >= MAIN_PERSON_SCORE && p.seen_keypoints() >= MIN_SEEN_KEYPOINTS)
        .max_by(|a, b| a.area().total_cmp(&b.area()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_is_scaled_padded_and_in_rgb_planes() {
        let image = RgbImage::filled(1280, 640, [10, 20, 30]);
        let (input, scale) = pose_input(&image);
        let size = POSE_SIZE as usize;
        let plane = size * size;
        assert_eq!(scale, 0.5);
        assert_eq!(input.len(), 3 * plane);
        // Inside the 640 × 320 picture: R, G and B planes.
        assert_eq!(
            [input[0], input[plane], input[2 * plane]],
            [10.0, 20.0, 30.0]
        );
        // Below it: padding.
        let below = 400 * size;
        assert_eq!(input[below], PAD);
        assert_eq!(input[2 * plane + below + 5], PAD);
    }

    fn output(candidates: &[([f32; 5], f32)]) -> (Vec<f32>, Vec<f32>) {
        let dets = candidates.iter().flat_map(|(d, _)| *d).collect();
        let keypoints = candidates
            .iter()
            .flat_map(|(_, s)| (0..KEYPOINTS).flat_map(move |i| [i as f32 * 2.0, 4.0, *s]))
            .collect();
        (dets, keypoints)
    }

    #[test]
    fn decodes_people_best_first_back_to_image_pixels() {
        let (dets, keypoints) = output(&[
            ([0.0, 0.0, 10.0, 10.0, 0.2], 1.0),     // too weak
            ([20.0, 40.0, 120.0, 240.0, 0.6], 0.9), // second
            ([10.0, 10.0, 50.0, 50.0, 0.95], 0.8),  // first
        ]);
        let people = decode_people(&dets, &keypoints, 0.5);
        assert_eq!(people.len(), 2);
        assert_eq!(people[0].score, 0.95);
        assert_eq!(people[0].bbox, [20.0, 20.0, 100.0, 100.0]);
        assert_eq!(people[1].bbox, [40.0, 80.0, 240.0, 480.0]);
        assert_eq!(
            people[1].keypoints[3],
            Keypoint {
                x: 12.0,
                y: 8.0,
                score: 0.9
            }
        );
        // Truncated output does not panic and yields what is complete.
        assert!(decode_people(&dets[..7], &keypoints[..30], 1.0).is_empty());
    }

    #[test]
    fn the_main_person_is_the_largest_confident_one() {
        let (dets, keypoints) = output(&[
            ([0.0, 0.0, 400.0, 400.0, 0.4], 0.9), // big but unsure
            ([0.0, 0.0, 100.0, 100.0, 0.9], 0.9), // small
            ([0.0, 0.0, 200.0, 300.0, 0.8], 0.9), // main
            ([0.0, 0.0, 500.0, 500.0, 0.9], 0.1), // nothing seen
        ]);
        let people = decode_people(&dets, &keypoints, 1.0);
        assert_eq!(main_person(&people).map(|p| p.area()), Some(60_000.0));
        assert!(main_person(&[]).is_none());
    }
}
