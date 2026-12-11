//! Suggested rejects of every leaf (`core::ranking::suggest_reject`).

use std::collections::HashMap;

use picturesque_core::photo::PhotoId;
use picturesque_core::ranking::{Contender, RejectReason, suggest_reject};

use crate::ports::catalog::StoredSeries;

/// The suggested reject of every photo that has one: photos of a leaf of
/// two or more, other than its best, compared with that best.
/// `contender` describes a photo without its rank score, which comes from
/// the leaf's ranking.
pub(super) fn suggested_rejects(
    series: &[StoredSeries],
    contender: impl Fn(PhotoId) -> Contender,
) -> HashMap<PhotoId, RejectReason> {
    let mut out = HashMap::new();
    for leaf in series.iter().filter(|s| s.members.len() > 1) {
        let with_score = |id: PhotoId| Contender {
            score: leaf
                .ranking
                .iter()
                .find(|r| r.id == id)
                .and_then(|r| r.score),
            ..contender(id)
        };
        let best = with_score(leaf.best);
        for id in leaf.members.iter().filter(|id| **id != leaf.best) {
            if let Some(reason) = suggest_reject(&with_score(*id), &best, leaf.best_chosen) {
                out.insert(*id, reason);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use picturesque_core::quality::TechnicalScores;
    use picturesque_core::ranking::Ranked;
    use picturesque_core::series::Subject;

    use super::*;

    fn leaf(members: &[i64], best: i64, scores: &[f32]) -> StoredSeries {
        let ids: Vec<PhotoId> = members.iter().map(|i| PhotoId(*i)).collect();
        StoredSeries {
            group: ids[0],
            group_start: None,
            group_members: ids.clone(),
            subject: Subject::Other,
            pose: None,
            view: 1,
            tag: String::new(),
            ranking: ids
                .iter()
                .zip(scores)
                .map(|(id, s)| Ranked {
                    id: *id,
                    score: Some(*s),
                })
                .collect(),
            members: ids,
            best: PhotoId(best),
            best_chosen: false,
        }
    }

    fn sharpness(variance: f32) -> Contender {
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
            score: None,
            rejected: false,
            signature: None,
        }
    }

    #[test]
    fn compares_each_photo_with_its_leafs_best_only() {
        // Photo 2 is blurred next to 1; photo 4 is alone in its leaf.
        let series = [leaf(&[1, 2, 3], 1, &[0.9, 0.3, 0.8]), leaf(&[4], 4, &[0.1])];
        let variance = |id: PhotoId| match id.0 {
            1 => 1_000.0,
            2 => 100.0,
            3 => 900.0,
            _ => 1.0,
        };
        let got = suggested_rejects(&series, |id| sharpness(variance(id)));
        assert_eq!(got.len(), 1);
        assert_eq!(got.get(&PhotoId(2)), Some(&RejectReason::Blurred));
    }
}
