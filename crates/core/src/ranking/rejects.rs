//! Suggested rejects: photos of a series leaf clearly worse than its best
//! photo (`docs/features/library.rst`). A suggestion is never a decision;
//! the user accepts it or not.

use serde::{Deserialize, Serialize};

use super::relative_sharpness;
use crate::quality::TechnicalScores;
use crate::similarity::Signature;

/// Why a photo is suggested for rejection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    /// Far less detail than the best photo.
    Blurred,
    /// Looks almost the same as the best photo and scores lower.
    Duplicate,
}

impl RejectReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blurred => "blurred",
            Self::Duplicate => "duplicate",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "blurred" => Some(Self::Blurred),
            "duplicate" => Some(Self::Duplicate),
            _ => None,
        }
    }
}

/// Relative sharpness (see [`relative_sharpness`]) at or below which a
/// photo is blurred next to the best: a quarter of its detail or less.
pub const BLURRED_AT_MOST: f32 = 0.5;

/// How much lower (0–1) a near-duplicate's rank score must be than the
/// best photo's, unless the user chose the best.
pub const DUPLICATE_MARGIN: f32 = 0.05;

/// A photo of a leaf, as the suggestion rule sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contender {
    pub scores: Option<TechnicalScores>,
    /// Its rank score in the leaf (`Ranked::score`).
    pub score: Option<f32>,
    pub rejected: bool,
    pub signature: Option<Signature>,
}

/// Whether `photo`, another photo of the leaf whose best is `best`, is
/// suggested for rejection, and why. `best_chosen`: the user chose the
/// best photo, so a near-duplicate needs no score margin. Rejected photos,
/// a rejected best, and photos not analyzed get no suggestion.
pub fn suggest_reject(
    photo: &Contender,
    best: &Contender,
    best_chosen: bool,
) -> Option<RejectReason> {
    if photo.rejected || best.rejected {
        return None;
    }
    let (mine, theirs) = (photo.scores?, best.scores?);
    if relative_sharpness(mine.laplacian_variance, theirs.laplacian_variance) <= BLURRED_AT_MOST {
        return Some(RejectReason::Blurred);
    }
    let alike = match (photo.signature, best.signature) {
        (Some(a), Some(b)) => a.is_near_duplicate(&b),
        _ => false,
    };
    let lower = match (photo.score, best.score) {
        (Some(mine), Some(theirs)) => best_chosen || mine <= theirs - DUPLICATE_MARGIN,
        _ => false,
    };
    (alike && lower).then_some(RejectReason::Duplicate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::similarity::Hash64;

    fn contender(variance: f32, score: f32, phash: u64) -> Contender {
        Contender {
            scores: Some(TechnicalScores {
                sharpness: 0.8,
                exposure: 0.8,
                noise: 0.8,
                overall: 0.8,
                laplacian_variance: variance,
                highlights_clipped: 0.0,
                shadows_clipped: 0.0,
                mean_brightness: 0.5,
                noise_sigma: 1.0,
            }),
            score: Some(score),
            rejected: false,
            signature: Some(Signature {
                phash: Hash64(phash),
            }),
        }
    }

    #[test]
    fn suggests_only_clearly_worse_photos() {
        let best = contender(1_000.0, 0.8, 0);
        let far = u64::MAX; // 64 bits apart: another scene
        let near = 0b111; // 3 bits apart
        // (photo, best chosen, expected)
        let cases = [
            // A quarter of the detail or less: blurred.
            (
                contender(250.0, 0.79, far),
                false,
                Some(RejectReason::Blurred),
            ),
            (
                contender(100.0, 0.7, far),
                false,
                Some(RejectReason::Blurred),
            ),
            // A third of the detail: not blurred enough.
            (contender(330.0, 0.7, far), false, None),
            // Near-duplicate scoring clearly lower.
            (
                contender(900.0, 0.74, near),
                false,
                Some(RejectReason::Duplicate),
            ),
            // Near-duplicate scoring about the same: keep both.
            (contender(950.0, 0.78, near), false, None),
            // ... unless the user chose the best.
            (
                contender(950.0, 0.78, near),
                true,
                Some(RejectReason::Duplicate),
            ),
            // Lower but another scene.
            (contender(900.0, 0.5, far), false, None),
            // Blurred wins over duplicate.
            (
                contender(200.0, 0.5, near),
                false,
                Some(RejectReason::Blurred),
            ),
        ];
        for (i, (photo, chosen, expected)) in cases.into_iter().enumerate() {
            assert_eq!(suggest_reject(&photo, &best, chosen), expected, "case {i}");
        }
    }

    #[test]
    fn rejected_or_unanalyzed_photos_get_no_suggestion() {
        let best = contender(1_000.0, 0.8, 0);
        let blurred = contender(10.0, 0.2, 0);
        let rejected = Contender {
            rejected: true,
            ..blurred
        };
        assert_eq!(suggest_reject(&rejected, &best, false), None);
        let best_rejected = Contender {
            rejected: true,
            ..best
        };
        assert_eq!(suggest_reject(&blurred, &best_rejected, false), None);
        let unanalyzed = Contender {
            scores: None,
            ..blurred
        };
        assert_eq!(suggest_reject(&unanalyzed, &best, false), None);
        assert_eq!(suggest_reject(&blurred, &unanalyzed, false), None);
        // No signature or score: no duplicate, but blur still counts.
        let bare = Contender {
            signature: None,
            score: None,
            ..contender(900.0, 0.5, 0)
        };
        assert_eq!(suggest_reject(&bare, &best, true), None);
        assert_eq!(
            suggest_reject(
                &Contender {
                    signature: None,
                    ..blurred
                },
                &best,
                false
            ),
            Some(RejectReason::Blurred)
        );
    }
}
