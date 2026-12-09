//! View angles within a pose: which photos look at the subject from the
//! same side.

use std::collections::HashMap;

use super::SeriesEdit;
use super::tree::SeriesFacts;
use crate::photo::PhotoId;

/// How many of a view's latest photos a new photo is compared with.
const LOOKBACK: usize = 3;

/// The view of each of `members` (a person's photos of one pose, in capture
/// order), numbered by head turn from left to right. Photos are split where
/// sorted yaws leave a gap above `max_gap_deg`; a photo without a yaw takes
/// the view of the photo before it.
pub fn person_views(members: &[&SeriesFacts<'_>], max_gap_deg: f32) -> Vec<usize> {
    let mut by_yaw: Vec<(f32, usize)> = members
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.yaw.filter(|y| y.is_finite()).map(|y| (y, i)))
        .collect();
    by_yaw.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut view_of: Vec<Option<usize>> = vec![None; members.len()];
    let mut view = 0;
    for (n, &(yaw, i)) in by_yaw.iter().enumerate() {
        if n > 0 && yaw - by_yaw[n - 1].0 > max_gap_deg {
            view += 1;
        }
        view_of[i] = Some(view);
    }
    carry_forward(&view_of)
}

/// Fills photos without a view from the one before; leading gaps from the
/// first photo that has one; no view at all is view 0.
pub(super) fn carry_forward(view_of: &[Option<usize>]) -> Vec<usize> {
    let first = view_of.iter().flatten().next().copied().unwrap_or(0);
    let mut last = first;
    view_of
        .iter()
        .map(|v| {
            last = v.unwrap_or(last);
            last
        })
        .collect()
}

/// The view of each of `members` (photos of a subject without a pose), by
/// look: a photo joins the first view with a recent photo that looks like
/// it, else starts one. Unlike a series, views need not be contiguous, so
/// returning to an earlier angle returns to its view. With nothing to
/// compare, a photo stays with the photo before it, and so does a photo the
/// user joined to the one before (a `Join` correction).
pub fn look_views(
    members: &[&SeriesFacts<'_>],
    max_distance: u32,
    joins: &HashMap<PhotoId, SeriesEdit>,
) -> Vec<usize> {
    let mut assigned: Vec<usize> = Vec::with_capacity(members.len());
    let mut views: Vec<Vec<usize>> = Vec::new();
    for (i, photo) in members.iter().enumerate() {
        let mut comparable = false;
        let mut found = None;
        for (v, view) in views.iter().enumerate() {
            for &m in view.iter().rev().take(LOOKBACK) {
                match members[m].input.alike(&photo.input, max_distance) {
                    Some(true) => {
                        comparable = true;
                        found = found.or(Some(v));
                    }
                    Some(false) => comparable = true,
                    None => {}
                }
            }
        }
        let joined = joins.get(&photo.input.id) == Some(&SeriesEdit::Join);
        let chosen = match (found, comparable, assigned.last()) {
            (_, _, Some(&prev)) if joined => prev,
            (Some(v), _, _) => v,
            (None, false, Some(&prev)) => prev,
            _ => {
                views.push(Vec::new());
                views.len() - 1
            }
        };
        views[chosen].push(i);
        assigned.push(chosen);
    }
    assigned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::series::tree::test_support::{facts_at, with_look};

    #[test]
    fn people_split_by_head_turn() {
        let yaws = [
            Some(-40.0),
            Some(-35.0),
            Some(0.0),
            None,
            Some(2.0),
            Some(45.0),
        ];
        let photos: Vec<_> = yaws
            .iter()
            .enumerate()
            .map(|(i, y)| {
                let mut f = facts_at(i as i64 + 1, i as i64);
                f.yaw = *y;
                f
            })
            .collect();
        let refs: Vec<&SeriesFacts> = photos.iter().collect();
        // Views: left (-40,-35), front (0,2 and the unknown after 0), right (45).
        assert_eq!(person_views(&refs, 30.0), [0, 0, 1, 1, 1, 2]);
        // No yaw anywhere: one view.
        let photos = [facts_at(1, 0), facts_at(2, 1)];
        let refs: Vec<&SeriesFacts> = photos.iter().collect();
        assert_eq!(person_views(&refs, 30.0), [0, 0]);
    }

    #[test]
    fn scenes_return_to_an_earlier_view() {
        let photos = [
            with_look(facts_at(1, 0), 1, 0),
            with_look(facts_at(2, 1), 1, 3),
            with_look(facts_at(3, 2), 2, 0),
            with_look(facts_at(4, 3), 1, 2),
            with_look(facts_at(5, 4), 2, 1),
        ];
        let refs: Vec<&SeriesFacts> = photos.iter().collect();
        assert_eq!(look_views(&refs, 16, &HashMap::new()), [0, 0, 1, 0, 1]);
    }

    #[test]
    fn a_joined_photo_stays_in_the_view_before_it() {
        let photos = [
            with_look(facts_at(1, 0), 1, 0),
            with_look(facts_at(2, 1), 2, 0),
            with_look(facts_at(3, 2), 3, 0),
        ];
        let refs: Vec<&SeriesFacts> = photos.iter().collect();
        let joins = HashMap::from([(PhotoId(2), SeriesEdit::Join)]);
        assert_eq!(look_views(&refs, 16, &joins), [0, 0, 1]);
    }

    #[test]
    fn photos_without_signals_stay_with_the_previous_one() {
        let photos = [
            with_look(facts_at(1, 0), 1, 0),
            facts_at(2, 1),
            facts_at(3, 2),
        ];
        let refs: Vec<&SeriesFacts> = photos.iter().collect();
        assert_eq!(look_views(&refs, 16, &HashMap::new()), [0, 0, 0]);
    }
}
