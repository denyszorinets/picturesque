//! Scoring a grouping against the user's decisions (`eval_people`,
//! issue #335): faces the user tied to a person by naming or merging are
//! the ground truth.

use std::collections::HashMap;

/// What the user said about one face, and where a grouping put it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Judged<'a> {
    /// The person shown for the face (after merges).
    pub person: i64,
    /// That person's name, if any.
    pub name: Option<&'a str>,
    /// The group the grouping gave the face; `None` when it was left out.
    pub group: Option<i64>,
}

/// Pair counts of a grouping.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Score {
    /// Pairs of faces of the same person.
    pub same: u64,
    /// Of those, pairs the grouping kept apart (or left out).
    pub split: u64,
    /// Pairs of faces of people with different names.
    pub apart: u64,
    /// Of those, pairs the grouping put together.
    pub joined: u64,
}

impl Score {
    /// Share of same-person pairs split, 0–1 (0 without pairs).
    pub fn split_rate(&self) -> f64 {
        ratio(self.split, self.same)
    }

    /// Share of differently named pairs joined, 0–1 (0 without pairs).
    pub fn join_rate(&self) -> f64 {
        ratio(self.joined, self.apart)
    }
}

fn ratio(a: u64, b: u64) -> f64 {
    if b == 0 { 0.0 } else { a as f64 / b as f64 }
}

fn pairs(n: u64) -> u64 {
    n * n.saturating_sub(1) / 2
}

/// Pairs within each class, over all classes.
fn pairs_within<K: std::hash::Hash + Eq>(keys: impl Iterator<Item = K>) -> u64 {
    let mut counts: HashMap<K, u64> = HashMap::new();
    for k in keys {
        *counts.entry(k).or_default() += 1;
    }
    counts.values().map(|n| pairs(*n)).sum()
}

/// Counts split and wrongly joined pairs of `faces`.
pub fn score(faces: &[Judged<'_>]) -> Score {
    let same = pairs_within(faces.iter().map(|f| f.person));
    let together = pairs_within(faces.iter().filter_map(|f| Some((f.person, f.group?))));
    let named: Vec<(&str, Option<i64>)> = faces
        .iter()
        .filter_map(|f| Some((f.name?, f.group)))
        .collect();
    let apart = pairs(named.len() as u64) - pairs_within(named.iter().map(|(n, _)| *n));
    let grouped = named.iter().filter_map(|(n, g)| Some((*n, (*g)?)));
    let in_group = pairs_within(grouped.clone().map(|(_, g)| g));
    let same_name_in_group = pairs_within(grouped);
    Score {
        same,
        split: same - together,
        apart,
        joined: in_group - same_name_in_group,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(person: i64, name: Option<&str>, group: Option<i64>) -> Judged<'_> {
        Judged {
            person,
            name,
            group,
        }
    }

    #[test]
    fn score_cases() {
        let ana = Some("Ana");
        let bo = Some("Bo");
        let cases: Vec<(&str, Vec<Judged>, Score)> = vec![
            ("nothing", vec![], Score::default()),
            (
                "right",
                vec![
                    face(1, ana, Some(7)),
                    face(1, ana, Some(7)),
                    face(2, bo, Some(8)),
                ],
                Score {
                    same: 1,
                    split: 0,
                    apart: 2,
                    joined: 0,
                },
            ),
            (
                "split, and a face left out",
                vec![
                    face(1, ana, Some(7)),
                    face(1, ana, Some(9)),
                    face(1, ana, None),
                ],
                Score {
                    same: 3,
                    split: 3,
                    apart: 0,
                    joined: 0,
                },
            ),
            (
                "two names joined",
                vec![
                    face(1, ana, Some(7)),
                    face(2, bo, Some(7)),
                    face(2, bo, Some(7)),
                ],
                Score {
                    same: 1,
                    split: 0,
                    apart: 2,
                    joined: 2,
                },
            ),
            (
                // Unnamed (merged) people only count for splits.
                "unnamed people",
                vec![face(1, None, Some(7)), face(2, None, Some(7))],
                Score {
                    same: 0,
                    split: 0,
                    apart: 0,
                    joined: 0,
                },
            ),
        ];
        for (name, faces, want) in cases {
            assert_eq!(score(&faces), want, "{name}");
        }
    }

    #[test]
    fn rates() {
        let s = Score {
            same: 4,
            split: 1,
            apart: 0,
            joined: 0,
        };
        assert_eq!((s.split_rate(), s.join_rate()), (0.25, 0.0));
    }
}
