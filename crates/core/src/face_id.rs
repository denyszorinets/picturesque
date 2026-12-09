//! Face signatures for telling people apart (SFace, `docs/features/ai.rst`).
//!
//! SFace reads a 112 × 112 face aligned to five reference points: the eyes,
//! the nose tip and the corners of the mouth. The points come from the
//! face mesh, which is already computed for the eyes.

use crate::faces::{Detection, MESH_SIZE, mesh_region};
use crate::pixels::RgbImage;

/// Side of the square the recognition model reads.
pub const IDENTITY_SIZE: u32 = 112;

/// Where the five points sit in the aligned face (SFace's template): left
/// eye, right eye (in the image), nose tip, left and right mouth corner.
const TEMPLATE: [(f32, f32); 5] = [
    (38.2946, 51.6963),
    (73.5318, 51.5014),
    (56.0252, 71.7366),
    (41.5493, 92.3655),
    (70.7299, 92.2041),
];

/// Face mesh landmarks behind the five points; an eye is the middle of its
/// two corners.
const EYE_LEFT: [usize; 2] = [33, 133];
const EYE_RIGHT: [usize; 2] = [362, 263];
const NOSE_TIP: usize = 1;
const MOUTH_LEFT: usize = 61;
const MOUTH_RIGHT: usize = 291;

/// The five points in image pixels, from the face mesh's flat output.
fn face_points(mesh: &[f32], face: &Detection) -> Option<[(f32, f32); 5]> {
    let (x0, y0, side) = mesh_region(face);
    let k = side / MESH_SIZE as f32;
    let (landmarks, _) = mesh.as_chunks::<3>();
    let at = |i: usize| landmarks.get(i).map(|l| (x0 + l[0] * k, y0 + l[1] * k));
    let middle = |[a, b]: [usize; 2]| {
        let (a, b) = (at(a)?, at(b)?);
        Some(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
    };
    Some([
        middle(EYE_LEFT)?,
        middle(EYE_RIGHT)?,
        at(NOSE_TIP)?,
        at(MOUTH_LEFT)?,
        at(MOUTH_RIGHT)?,
    ])
}

/// Rotation-with-scale `(a, b)` and the two centres of the similarity
/// transform that best maps `from` onto `to` (least squares).
fn fit(from: &[(f32, f32); 5], to: &[(f32, f32); 5]) -> (f32, f32, (f32, f32), (f32, f32)) {
    let centre = |p: &[(f32, f32); 5]| {
        let n = p.len() as f32;
        (
            p.iter().map(|q| q.0).sum::<f32>() / n,
            p.iter().map(|q| q.1).sum::<f32>() / n,
        )
    };
    let (cf, ct) = (centre(from), centre(to));
    let (mut dot, mut cross, mut norm) = (0.0, 0.0, 0.0);
    for (f, t) in from.iter().zip(to) {
        let (fx, fy) = (f.0 - cf.0, f.1 - cf.1);
        let (tx, ty) = (t.0 - ct.0, t.1 - ct.1);
        dot += fx * tx + fy * ty;
        cross += fx * ty - fy * tx;
        norm += fx * fx + fy * fy;
    }
    (dot / norm, cross / norm, cf, ct)
}

/// The recognition model's input for a face: 112 × 112, aligned, channels
/// first, B, G, R with values 0–255. `None` when the mesh lacks a landmark
/// or the points collapse.
pub fn identity_input(image: &RgbImage, face: &Detection, mesh: &[f32]) -> Option<Vec<f32>> {
    let points = face_points(mesh, face)?;
    let (a, b, from, to) = fit(&points, &TEMPLATE);
    let scale2 = a * a + b * b;
    if !scale2.is_finite() || scale2 < 1e-9 {
        return None;
    }
    let n = IDENTITY_SIZE as usize;
    let mut out = vec![0.0f32; 3 * n * n];
    let (max_x, max_y) = (image.width() as f32 - 1.0, image.height() as f32 - 1.0);
    for y in 0..n {
        for x in 0..n {
            // Aligned pixel back to the photo: the inverse transform.
            let (dx, dy) = (x as f32 - to.0, y as f32 - to.1);
            let sx = ((a * dx + b * dy) / scale2 + from.0).clamp(0.0, max_x);
            let sy = ((a * dy - b * dx) / scale2 + from.1).clamp(0.0, max_y);
            let (ix, iy) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - ix, sy - iy);
            let (x1, y1) = ((ix + 1.0).min(max_x) as u32, (iy + 1.0).min(max_y) as u32);
            let (ix, iy) = (ix as u32, iy as u32);
            let (p00, p10) = (image.pixel(ix, iy), image.pixel(x1, iy));
            let (p01, p11) = (image.pixel(ix, y1), image.pixel(x1, y1));
            for c in 0..3 {
                let at = |p: [u8; 3]| f32::from(p[c]);
                let top = at(p00) * (1.0 - fx) + at(p10) * fx;
                let bottom = at(p01) * (1.0 - fx) + at(p11) * fx;
                // Output planes are B, G, R.
                out[(2 - c) * n * n + y * n + x] = top * (1.0 - fy) + bottom * fy;
            }
        }
    }
    Some(out)
}

/// A signature as stored: scaled to unit length and rounded to three
/// decimals.
pub fn signature(embedding: &[f32]) -> Option<Vec<f32>> {
    let norm = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
    (norm > f32::EPSILON && norm.is_finite()).then(|| {
        embedding
            .iter()
            .map(|x| (x / norm * 1000.0).round() / 1000.0)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mesh whose five points are the template scaled by `s` and moved by
    /// (`dx`, `dy`) in the mesh's own 256-pixel space.
    fn mesh(s: f32, dx: f32, dy: f32) -> Vec<f32> {
        let mut mesh = vec![0.0f32; 478 * 3];
        let mut put = |i: usize, p: (f32, f32)| {
            mesh[i * 3] = p.0 * s + dx;
            mesh[i * 3 + 1] = p.1 * s + dy;
        };
        put(EYE_LEFT[0], (TEMPLATE[0].0 - 5.0, TEMPLATE[0].1));
        put(EYE_LEFT[1], (TEMPLATE[0].0 + 5.0, TEMPLATE[0].1));
        put(EYE_RIGHT[0], (TEMPLATE[1].0 - 5.0, TEMPLATE[1].1));
        put(EYE_RIGHT[1], (TEMPLATE[1].0 + 5.0, TEMPLATE[1].1));
        put(NOSE_TIP, TEMPLATE[2]);
        put(MOUTH_LEFT, TEMPLATE[3]);
        put(MOUTH_RIGHT, TEMPLATE[4]);
        mesh
    }

    #[test]
    fn a_face_already_in_place_is_copied() {
        // The mesh region of a 256-pixel face is the 320-pixel square
        // around it; scale the template up to land on it exactly.
        let face = Detection {
            x: 0.0,
            y: 0.0,
            width: 256.0,
            height: 256.0,
            score: 1.0,
        };
        let (x0, y0, side) = mesh_region(&face);
        let k = MESH_SIZE as f32 / side;
        // Image pixel (px, py) = template point 1:1 on a 112 canvas offset
        // by (40, 40): put the mesh points there.
        let m = mesh(1.0, 0.0, 0.0);
        let shifted: Vec<f32> = m
            .chunks(3)
            .flat_map(|l| [(l[0] + 40.0 - x0) * k, (l[1] + 40.0 - y0) * k, 0.0])
            .collect();
        let image = RgbImage::from_fn(300, 300, |x, y| [(x % 256) as u8, (y % 256) as u8, 7]);
        let input = identity_input(&image, &face, &shifted).unwrap();
        let n = IDENTITY_SIZE as usize;
        assert_eq!(input.len(), 3 * n * n);
        // Aligned (x, y) is image (x + 40, y + 40); planes are B, G, R.
        let at = |c: usize, x: usize, y: usize| input[c * n * n + y * n + x];
        assert!((at(2, 10, 20) - 50.0).abs() < 1.0, "R {}", at(2, 10, 20));
        assert!((at(1, 10, 20) - 60.0).abs() < 1.0, "G {}", at(1, 10, 20));
        assert!((at(0, 10, 20) - 7.0).abs() < 1.0);
    }

    #[test]
    fn a_missing_landmark_gives_no_input() {
        let face = Detection {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
            score: 1.0,
        };
        let image = RgbImage::filled(200, 200, [1, 2, 3]);
        assert!(identity_input(&image, &face, &[0.0; 30]).is_none());
        // All points on one spot: no transform.
        assert!(identity_input(&image, &face, &vec![0.0; 478 * 3]).is_none());
    }

    #[test]
    fn signatures_have_unit_length() {
        let s = signature(&[3.0, 4.0]).unwrap();
        assert_eq!(s, [0.6, 0.8]);
        assert!(signature(&[0.0, 0.0]).is_none());
    }
}
