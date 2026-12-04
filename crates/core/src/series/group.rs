//! Time groups: photos shot at one spot in one stretch of time.

use std::collections::HashMap;

use chrono::NaiveDateTime;

use super::SeriesEdit;
use super::tree::SeriesFacts;
use crate::metadata::GeoPoint;
use crate::photo::PhotoId;

/// When a new time group starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupSettings {
    /// Longest pause between consecutive photos of a group.
    pub gap_seconds: u32,
    /// Farthest two consecutive photos with GPS may be apart.
    pub gps_jump_m: f64,
}

impl Default for GroupSettings {
    fn default() -> Self {
        Self {
            gap_seconds: 600,
            gps_jump_m: 200.0,
        }
    }
}

/// Great-circle distance in metres.
fn distance_m(a: GeoPoint, b: GeoPoint) -> f64 {
    const EARTH_RADIUS_M: f64 = 6_371_000.0;
    let (lat_a, lat_b) = (a.latitude().to_radians(), b.latitude().to_radians());
    let dlat = lat_b - lat_a;
    let dlon = (b.longitude() - a.longitude()).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat_a.cos() * lat_b.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().asin()
}

/// Splits photos into time groups of at least two, each in capture order,
/// ordered by first photo. Undated photos are in no group. A `Split` edit
/// starts a group at that photo, a `Join` keeps it with the one before.
pub fn group_photos<'a, 'b>(
    photos: &'b [SeriesFacts<'a>],
    edits: &HashMap<PhotoId, SeriesEdit>,
    settings: GroupSettings,
) -> Vec<Vec<&'b SeriesFacts<'a>>> {
    let mut dated: Vec<(NaiveDateTime, &SeriesFacts)> = photos
        .iter()
        .filter_map(|p| p.input.captured.map(|t| (t, p)))
        .collect();
    dated.sort_by_key(|(t, p)| (*t, p.input.id));

    let mut groups: Vec<Vec<&SeriesFacts>> = Vec::new();
    let mut current: Vec<&SeriesFacts> = Vec::new();
    let mut previous: Option<(NaiveDateTime, &SeriesFacts)> = None;
    for (time, photo) in dated {
        let joins = previous.is_some_and(|(prev_time, prev)| match edits.get(&photo.input.id) {
            Some(SeriesEdit::Split) => false,
            Some(SeriesEdit::Join) => true,
            None => {
                let near_in_time =
                    (time - prev_time).num_seconds() <= i64::from(settings.gap_seconds);
                let near_in_space = match (prev.gps, photo.gps) {
                    (Some(a), Some(b)) => distance_m(a, b) <= settings.gps_jump_m,
                    _ => true,
                };
                near_in_time && near_in_space
            }
        });
        if !joins && current.len() >= 2 {
            groups.push(std::mem::take(&mut current));
        } else if !joins {
            current.clear();
        }
        current.push(photo);
        previous = Some((time, photo));
    }
    if current.len() >= 2 {
        groups.push(current);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::series::tree::test_support::facts_at;

    type Shot = (i64, i64, Option<(f64, f64)>);

    fn run(shots: &[Shot], edits: &[(i64, SeriesEdit)]) -> Vec<Vec<i64>> {
        let photos: Vec<_> = shots
            .iter()
            .map(|&(id, s, gps)| {
                let mut f = facts_at(id, s);
                f.gps = gps.and_then(|(la, lo)| GeoPoint::new(la, lo));
                f
            })
            .collect();
        let edits = edits.iter().map(|(id, e)| (PhotoId(*id), *e)).collect();
        group_photos(&photos, &edits, GroupSettings::default())
            .iter()
            .map(|g| g.iter().map(|p| p.input.id.0).collect())
            .collect()
    }

    #[test]
    fn splits_on_time_gaps_and_drops_singletons() {
        let shots = [
            (1, 0, None),
            (2, 300, None),
            (3, 900, None),
            // 20 minutes later.
            (4, 2100, None),
            (5, 2200, None),
            // Alone.
            (6, 9000, None),
        ];
        assert_eq!(run(&shots, &[]), [vec![1, 2, 3], vec![4, 5]]);
    }

    #[test]
    fn splits_on_a_gps_jump_only_when_both_have_gps() {
        let a = Some((38.7223, -9.1393));
        let far = Some((38.7600, -9.1393)); // about 4 km north
        let shots = [(1, 0, a), (2, 60, a), (3, 120, far), (4, 180, far)];
        assert_eq!(run(&shots, &[]), [vec![1, 2], vec![3, 4]]);
        let shots = [(1, 0, a), (2, 60, None), (3, 120, far), (4, 180, None)];
        assert_eq!(run(&shots, &[]), [vec![1, 2, 3, 4]]);
    }

    #[test]
    fn edits_override_the_automatic_boundary() {
        let shots = [(1, 0, None), (2, 10, None), (3, 20, None), (4, 30, None)];
        assert_eq!(
            run(&shots, &[(3, SeriesEdit::Split)]),
            [vec![1, 2], vec![3, 4]]
        );
        let shots = [
            (1, 0, None),
            (2, 10, None),
            (3, 5000, None),
            (4, 5010, None),
        ];
        assert_eq!(run(&shots, &[(3, SeriesEdit::Join)]), [vec![1, 2, 3, 4]]);
    }

    #[test]
    fn undated_photos_are_ignored_and_input_order_does_not_matter() {
        let mut photos = vec![facts_at(2, 10), facts_at(1, 0), facts_at(3, 20)];
        photos[2].input.captured = None;
        let groups = group_photos(&photos, &HashMap::new(), GroupSettings::default());
        let ids: Vec<Vec<i64>> = groups
            .iter()
            .map(|g| g.iter().map(|p| p.input.id.0).collect())
            .collect();
        assert_eq!(ids, [vec![1, 2]]);
    }
}
