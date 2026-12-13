//! Faces the user tied to a person (ADR-0022), found again by position.
//!
//! A pin stores the box of a face, not its index, so it survives a new
//! faces analysis that numbers the faces differently.

/// A face box: left, top, width and height as fractions of the photo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A pin holds the face whose box overlaps its own at least this much
/// (intersection over union).
pub const PIN_MIN_IOU: f32 = 0.5;

/// Intersection over union of two boxes; 0 for empty boxes.
pub fn iou(a: FaceRect, b: FaceRect) -> f32 {
    let w = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
    let h = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    let inter = w * h;
    let union = a.width * a.height + b.width * b.height - inter;
    if union > f32::EPSILON {
        inter / union
    } else {
        0.0
    }
}

/// The face each pin holds (an index into `faces`), or `None`. Each face
/// is held by at most one pin: the best overlapping pairs are matched
/// first, ties by pin and then face order.
pub fn match_pins(pins: &[FaceRect], faces: &[FaceRect]) -> Vec<Option<usize>> {
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (p, pin) in pins.iter().enumerate() {
        for (f, face) in faces.iter().enumerate() {
            let overlap = iou(*pin, *face);
            if overlap >= PIN_MIN_IOU {
                pairs.push((overlap, p, f));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut held = vec![None; pins.len()];
    let mut taken = vec![false; faces.len()];
    for (_, p, f) in pairs {
        if held[p].is_none() && !taken[f] {
            held[p] = Some(f);
            taken[f] = true;
        }
    }
    held
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> FaceRect {
        FaceRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn iou_cases() {
        let a = rect(0.0, 0.0, 0.2, 0.2);
        let cases = [
            ("same box", a, 1.0),
            ("apart", rect(0.5, 0.5, 0.2, 0.2), 0.0),
            ("touching", rect(0.2, 0.0, 0.2, 0.2), 0.0),
            // Overlap 0.1 x 0.2 = 0.02; union 0.04 + 0.04 - 0.02 = 0.06.
            ("half shifted", rect(0.1, 0.0, 0.2, 0.2), 1.0 / 3.0),
            ("empty", rect(0.0, 0.0, 0.0, 0.0), 0.0),
        ];
        for (name, b, want) in cases {
            assert!((iou(a, b) - want).abs() < 1e-5, "{name}: {}", iou(a, b));
        }
    }

    /// Name, pins, faces, and the face each pin should hold.
    type Case = (
        &'static str,
        Vec<FaceRect>,
        Vec<FaceRect>,
        Vec<Option<usize>>,
    );

    #[test]
    fn match_cases() {
        let left = rect(0.1, 0.1, 0.2, 0.2);
        let right = rect(0.6, 0.1, 0.2, 0.2);
        let nudged = rect(0.11, 0.12, 0.2, 0.19);
        let cases: Vec<Case> = vec![
            (
                "exact boxes",
                vec![left, right],
                vec![right, left],
                vec![Some(1), Some(0)],
            ),
            (
                "a slightly moved box",
                vec![left],
                vec![right, nudged],
                vec![Some(1)],
            ),
            ("no overlap", vec![left], vec![right], vec![None]),
            ("no faces", vec![left], vec![], vec![None]),
            (
                "one face, two pins: the closer pin wins",
                vec![nudged, left],
                vec![left],
                vec![None, Some(0)],
            ),
            (
                "equal pins: the first wins",
                vec![left, left],
                vec![left],
                vec![Some(0), None],
            ),
        ];
        for (name, pins, faces, want) in cases {
            assert_eq!(match_pins(&pins, &faces), want, "{name}");
        }
    }
}
