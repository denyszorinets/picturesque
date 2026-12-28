//! Eye crops for the OCEC open/closed eye classifier
//! (`docs/features/ai.rst`).
//!
//! The face mesh places the eye corners; each eye is cut out of the photo
//! around them, scaled to the classifier's input, and the classifier tells
//! how likely the eye is open.

use crate::faces::{Detection, MESH_SIZE, mesh_region};
use crate::pixels::RgbImage;

/// The classifier's input size: height × width, RGB channels first,
/// values 0–1.
pub const EYE_HEIGHT: u32 = 24;
pub const EYE_WIDTH: u32 = 40;

/// Face mesh landmarks of each eye's outer and inner corner.
const RIGHT_CORNERS: [usize; 2] = [33, 133];
const LEFT_CORNERS: [usize; 2] = [362, 263];

/// The crop is this many times wider than the distance between the eye's
/// corners, so it holds the lids, as the classifier's training crops do.
const CROP_WIDTH: f32 = 1.4;

/// Eyes narrower than this (pixels between the corners, in the analysis
/// image) are too small for the classifier.
pub const MIN_EYE_WIDTH: f32 = 6.0;

/// Eyes are closed when the classifier's probability of open eyes,
/// averaged over both eyes, is below this (the threshold of OCEC's demo).
pub const OPEN_EYES: f32 = 0.5;

/// A region of the photo in pixels: left, top, width, height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyeBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// The crops of the right and left eye, from the face mesh's flat output
/// (x, y, z per landmark, in mesh input pixels); `None` when the mesh is
/// short or an eye is smaller than [`MIN_EYE_WIDTH`].
pub fn eye_boxes(mesh: &[f32], face: &Detection) -> Option<[EyeBox; 2]> {
    let (x0, y0, side) = mesh_region(face);
    let k = side / MESH_SIZE as f32;
    let (landmarks, _) = mesh.as_chunks::<3>();
    let at = |i: usize| landmarks.get(i).map(|l| (x0 + l[0] * k, y0 + l[1] * k));
    let eye = |[a, b]: [usize; 2]| -> Option<EyeBox> {
        let (a, b) = (at(a)?, at(b)?);
        let span = (a.0 - b.0).hypot(a.1 - b.1);
        if !span.is_finite() || span < MIN_EYE_WIDTH {
            return None;
        }
        let width = span * CROP_WIDTH;
        let height = width * EYE_HEIGHT as f32 / EYE_WIDTH as f32;
        let (cx, cy) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        Some(EyeBox {
            x: cx - width / 2.0,
            y: cy - height / 2.0,
            width,
            height,
        })
    };
    Some([eye(RIGHT_CORNERS)?, eye(LEFT_CORNERS)?])
}

/// The classifier's input for one eye: the box scaled to
/// [`EYE_WIDTH`] × [`EYE_HEIGHT`] with bilinear sampling (edges repeated
/// outside the photo), RGB planes, values 0–1.
pub fn eye_input(image: &RgbImage, eye: &EyeBox) -> Vec<f32> {
    let (w, h) = (EYE_WIDTH as usize, EYE_HEIGHT as usize);
    let mut out = vec![0.0f32; 3 * w * h];
    let (max_x, max_y) = (image.width() as f32 - 1.0, image.height() as f32 - 1.0);
    if max_x < 0.0 || max_y < 0.0 {
        return out;
    }
    let (sx, sy) = (eye.width / w as f32, eye.height / h as f32);
    for y in 0..h {
        for x in 0..w {
            // Pixel centres, as image resizers sample them.
            let px = (eye.x + (x as f32 + 0.5) * sx - 0.5).clamp(0.0, max_x);
            let py = (eye.y + (y as f32 + 0.5) * sy - 0.5).clamp(0.0, max_y);
            let (ix, iy) = (px.floor(), py.floor());
            let (fx, fy) = (px - ix, py - iy);
            let (x1, y1) = ((ix + 1.0).min(max_x) as u32, (iy + 1.0).min(max_y) as u32);
            let (ix, iy) = (ix as u32, iy as u32);
            let (p00, p10) = (image.pixel(ix, iy), image.pixel(x1, iy));
            let (p01, p11) = (image.pixel(ix, y1), image.pixel(x1, y1));
            for c in 0..3 {
                let at = |p: [u8; 3]| f32::from(p[c]);
                let top = at(p00) * (1.0 - fx) + at(p10) * fx;
                let bottom = at(p01) * (1.0 - fx) + at(p11) * fx;
                out[c * w * h + y * w + x] = (top * (1.0 - fy) + bottom * fy) / 255.0;
            }
        }
    }
    out
}

/// Whether a face's eyes are closed, from the classifier's probability of
/// open eyes for each eye and the eyes' boxes. Each eye counts by its
/// width: on a turned head the far eye is foreshortened, often hidden
/// behind the nose, and its crop is unreliable.
pub fn eyes_closed(open: [f32; 2], eyes: &[EyeBox; 2]) -> bool {
    let (a, b) = (eyes[0].width, eyes[1].width);
    (open[0] * a + open[1] * b) / (a + b) < OPEN_EYES
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A face whose mesh region starts at the origin with mesh pixels equal
    /// to image pixels.
    fn face() -> Detection {
        let side = MESH_SIZE as f32 / crate::faces::CROP_SCALE;
        Detection {
            x: (MESH_SIZE as f32 - side) / 2.0,
            y: (MESH_SIZE as f32 - side) / 2.0,
            width: side,
            height: side,
            score: 0.95,
        }
    }

    fn mesh(corners: [(usize, (f32, f32)); 4]) -> Vec<f32> {
        let mut mesh = vec![0.0f32; 478 * 3];
        for (i, (x, y)) in corners {
            mesh[i * 3] = x;
            mesh[i * 3 + 1] = y;
        }
        mesh
    }

    #[test]
    fn boxes_are_centred_on_the_eyes_with_the_input_aspect() {
        let mesh = mesh([
            (33, (80.0, 100.0)),
            (133, (110.0, 100.0)),
            (362, (150.0, 104.0)),
            (263, (180.0, 104.0)),
        ]);
        let [right, left] = eye_boxes(&mesh, &face()).unwrap();
        for (b, cx, cy) in [(right, 95.0, 100.0), (left, 165.0, 104.0)] {
            assert!((b.width - 42.0).abs() < 1e-3, "{b:?}");
            assert!((b.height - 25.2).abs() < 1e-3, "{b:?}");
            assert!((b.x + b.width / 2.0 - cx).abs() < 1e-3, "{b:?}");
            assert!((b.y + b.height / 2.0 - cy).abs() < 1e-3, "{b:?}");
        }
    }

    #[test]
    fn tiny_eyes_and_short_meshes_have_no_boxes() {
        let tiny = mesh([
            (33, (80.0, 100.0)),
            (133, (84.0, 100.0)),
            (362, (150.0, 104.0)),
            (263, (180.0, 104.0)),
        ]);
        assert!(eye_boxes(&tiny, &face()).is_none());
        assert!(eye_boxes(&vec![0.0; 300], &face()).is_none());
    }

    #[test]
    fn input_is_rgb_planes_scaled_to_one() {
        // Left half red, right half blue.
        let (w, h) = (20u32, 10u32);
        let data = (0..w * h)
            .flat_map(|i| {
                if i % w < w / 2 {
                    [255, 0, 0]
                } else {
                    [0, 0, 255]
                }
            })
            .collect();
        let image = RgbImage::new(w, h, data).unwrap();
        let input = eye_input(
            &image,
            &EyeBox {
                x: 0.0,
                y: 0.0,
                width: w as f32,
                height: h as f32,
            },
        );
        let plane = (EYE_WIDTH * EYE_HEIGHT) as usize;
        assert_eq!(input.len(), 3 * plane);
        let at = |c: usize, x: usize| input[c * plane + 5 * EYE_WIDTH as usize + x];
        assert_eq!((at(0, 0), at(1, 0), at(2, 0)), (1.0, 0.0, 0.0));
        let last = EYE_WIDTH as usize - 1;
        assert_eq!((at(0, last), at(1, last), at(2, last)), (0.0, 0.0, 1.0));
    }

    #[test]
    fn boxes_outside_the_photo_repeat_its_edge() {
        let image = RgbImage::new(4, 4, vec![128; 48]).unwrap();
        let input = eye_input(
            &image,
            &EyeBox {
                x: -10.0,
                y: -10.0,
                width: 30.0,
                height: 18.0,
            },
        );
        assert!(input.iter().all(|v| (v - 128.0 / 255.0).abs() < 1e-6));
    }

    #[test]
    fn eyes_are_closed_below_the_threshold_the_wider_eye_counting_more() {
        let eye = |width: f32| EyeBox {
            x: 0.0,
            y: 0.0,
            width,
            height: width * 0.6,
        };
        let even = [eye(40.0), eye(40.0)];
        // A turned head: the far eye is half as wide.
        let turned = [eye(20.0), eye(40.0)];
        for (open, eyes, closed) in [
            ([0.9, 0.95], even, false),
            ([0.05, 0.1], even, true),
            ([0.6, 0.45], even, false),
            ([0.9, 0.05], even, true),
            // The far eye reads open, the near one closed: closed.
            ([0.99, 0.05], turned, true),
            ([0.05, 0.99], turned, false),
        ] {
            assert_eq!(eyes_closed(open, &eyes), closed, "{open:?} {eyes:?}");
        }
    }
}
