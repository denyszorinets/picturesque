//! Series and their inputs on SQLite.

use chrono::NaiveDateTime;
use picturesque_app::ports::catalog::{
    AnalyzerId, CatalogError, PhotoScore, SeriesPhoto, StoredSeries,
};
use picturesque_core::metadata::{Exposure, ExposureTime, GeoPoint};
use picturesque_core::photo::PhotoId;
use picturesque_core::ranking::Ranked;
use picturesque_core::series::{EditLevel, SeriesEdit, Subject};
use rusqlite::{OptionalExtension, params};

use super::photos::TIME_FORMAT;
use super::{SqliteCatalog, storage};

impl SqliteCatalog {
    pub(super) fn load_capture_times(
        &self,
    ) -> Result<Vec<(PhotoId, Option<NaiveDateTime>)>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT id, captured_local FROM photo ORDER BY id")
            .map_err(storage)?;
        stmt.query_map([], |row| {
            let local: Option<String> = row.get(1)?;
            Ok((
                PhotoId(row.get(0)?),
                local.and_then(|l| NaiveDateTime::parse_from_str(&l, TIME_FORMAT).ok()),
            ))
        })
        .map_err(storage)?
        .collect::<Result<_, _>>()
        .map_err(storage)
    }

    pub(super) fn load_series_photos(&self) -> Result<Vec<SeriesPhoto>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare(
                "SELECT id, captured_local, gps_lat, gps_lon, iso, f_number,
                        exposure_num, exposure_den, focal_length_mm
                 FROM photo ORDER BY id",
            )
            .map_err(storage)?;
        stmt.query_map([], |row| {
            let local: Option<String> = row.get(1)?;
            let gps = match (row.get::<_, Option<f64>>(2)?, row.get::<_, Option<f64>>(3)?) {
                (Some(lat), Some(lon)) => GeoPoint::new(lat, lon),
                _ => None,
            };
            let exposure_time = match (row.get::<_, Option<u32>>(6)?, row.get::<_, Option<u32>>(7)?)
            {
                (Some(numerator), Some(denominator)) => Some(ExposureTime {
                    numerator,
                    denominator,
                }),
                _ => None,
            };
            Ok(SeriesPhoto {
                id: PhotoId(row.get(0)?),
                captured: local.and_then(|l| NaiveDateTime::parse_from_str(&l, TIME_FORMAT).ok()),
                gps,
                exposure: Exposure {
                    iso: row.get(4)?,
                    f_number: row.get(5)?,
                    exposure_time,
                    focal_length_mm: row.get(8)?,
                },
            })
        })
        .map_err(storage)?
        .collect::<Result<_, _>>()
        .map_err(storage)
    }

    pub(super) fn load_analysis_results(
        &self,
        analyzer: AnalyzerId,
    ) -> Result<Vec<(PhotoId, serde_json::Value)>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare(
                "SELECT photo_id, result FROM analysis WHERE analyzer = ?1 AND version = ?2 ORDER BY photo_id",
            )
            .map_err(storage)?;
        let rows = stmt
            .query_map(params![analyzer.name, analyzer.version], |row| {
                Ok((PhotoId(row.get(0)?), row.get::<_, String>(1)?))
            })
            .map_err(storage)?;
        rows.map(|r| {
            let (id, json) = r.map_err(storage)?;
            Ok((id, serde_json::from_str(&json).map_err(storage)?))
        })
        .collect()
    }

    pub(super) fn load_series_edits(
        &self,
    ) -> Result<Vec<(PhotoId, EditLevel, SeriesEdit)>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT photo_id, level, kind FROM series_edit ORDER BY photo_id, level")
            .map_err(storage)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    PhotoId(row.get(0)?),
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(storage)?;
        rows.map(|r| {
            let (id, level, kind) = r.map_err(storage)?;
            let level = EditLevel::from_name(&level)
                .ok_or_else(|| CatalogError::Storage(format!("unknown edit level `{level}`")))?;
            let edit = SeriesEdit::from_name(&kind)
                .ok_or_else(|| CatalogError::Storage(format!("unknown series edit `{kind}`")))?;
            Ok((id, level, edit))
        })
        .collect()
    }

    pub(super) fn save_series_edit(
        &self,
        id: PhotoId,
        level: EditLevel,
        edit: Option<SeriesEdit>,
    ) -> Result<(), CatalogError> {
        let conn = self.conn();
        match edit {
            Some(edit) => conn.execute(
                "INSERT INTO series_edit (photo_id, level, kind) VALUES (?1, ?2, ?3)
                 ON CONFLICT (photo_id, level) DO UPDATE SET kind = excluded.kind",
                params![id.0, level.as_str(), edit.as_str()],
            ),
            None => conn.execute(
                "DELETE FROM series_edit WHERE photo_id = ?1 AND level = ?2",
                params![id.0, level.as_str()],
            ),
        }
        .map_err(storage)?;
        Ok(())
    }

    pub(super) fn save_series(&self, series: &[StoredSeries]) -> Result<(), CatalogError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(storage)?;
        tx.execute("DELETE FROM series_member", [])
            .map_err(storage)?;
        {
            let mut insert = tx
                .prepare(
                    "INSERT INTO series_member (photo_id, series_id, position, rank, score, best,
                         leaf_id, subject, pose, view, settings_tag, group_start)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(storage)?;
            for s in series {
                let Some(first) = s.members.first() else {
                    continue;
                };
                let start = s.group_start.map(|t| t.format(TIME_FORMAT).to_string());
                for (index, id) in s.members.iter().enumerate() {
                    let rank = s.ranking.iter().position(|r| r.id == *id);
                    let score = rank.and_then(|r| s.ranking[r].score);
                    let best =
                        (s.best == *id).then_some(if s.best_chosen { "user" } else { "auto" });
                    let position = s
                        .group_members
                        .iter()
                        .position(|m| m == id)
                        .unwrap_or(index);
                    insert
                        .execute(params![
                            id.0,
                            s.group.0,
                            position as i64,
                            rank.unwrap_or(index) as i64,
                            score,
                            best,
                            first.0,
                            s.subject.as_str(),
                            s.pose,
                            s.view,
                            s.tag,
                            start
                        ])
                        .map_err(storage)?;
                }
            }
        }
        tx.commit().map_err(storage)
    }

    pub(super) fn load_series_of(&self, id: PhotoId) -> Result<Option<StoredSeries>, CatalogError> {
        self.read(|conn| {
            let Some((group, leaf)) = conn
                .query_row(
                    "SELECT series_id, leaf_id FROM series_member WHERE photo_id = ?1",
                    params![id.0],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
                )
                .optional()
                .map_err(storage)?
            else {
                return Ok(None);
            };
            let mut stmt = conn
                .prepare(
                    "SELECT photo_id, leaf_id, rank, score, best, subject, pose, view, settings_tag,
                            group_start
                     FROM series_member WHERE series_id = ?1 ORDER BY position",
                )
                .map_err(storage)?;
            struct Row {
                id: PhotoId,
                leaf: i64,
                rank: i64,
                score: Option<f32>,
                best: Option<String>,
                subject: String,
                pose: Option<u32>,
                view: u32,
                tag: String,
                start: Option<String>,
            }
            let rows: Vec<Row> = stmt
                .query_map(params![group], |row| {
                    Ok(Row {
                        id: PhotoId(row.get(0)?),
                        leaf: row.get(1)?,
                        rank: row.get(2)?,
                        score: row.get(3)?,
                        best: row.get(4)?,
                        subject: row.get(5)?,
                        pose: row.get(6)?,
                        view: row.get(7)?,
                        tag: row.get(8)?,
                        start: row.get(9)?,
                    })
                })
                .map_err(storage)?
                .collect::<Result<_, _>>()
                .map_err(storage)?;
            let group_members: Vec<PhotoId> = rows.iter().map(|r| r.id).collect();
            let mut mine: Vec<&Row> = rows.iter().filter(|r| r.leaf == leaf).collect();
            let first = mine
                .first()
                .ok_or_else(|| CatalogError::Storage(format!("leaf {leaf} has no photos")))?;
            let (best, best_chosen) = mine
                .iter()
                .find_map(|r| r.best.as_deref().map(|b| (r.id, b == "user")))
                .ok_or_else(|| CatalogError::Storage(format!("leaf {leaf} has no best photo")))?;
            let (subject, pose, view, tag) = (
                Subject::from_name(&first.subject).unwrap_or(Subject::Other),
                first.pose,
                first.view,
                first.tag.clone(),
            );
            let group_start = first
                .start
                .as_deref()
                .and_then(|t| NaiveDateTime::parse_from_str(t, TIME_FORMAT).ok());
            let members: Vec<PhotoId> = mine.iter().map(|r| r.id).collect();
            mine.sort_by_key(|r| (r.rank, r.id));
            Ok(Some(StoredSeries {
                group: PhotoId(group),
                group_start,
                group_members,
                subject,
                pose,
                view,
                tag,
                members,
                ranking: mine
                    .into_iter()
                    .map(|r| Ranked {
                        id: r.id,
                        score: r.score,
                    })
                    .collect(),
                best,
                best_chosen,
            }))
        })
    }

    pub(super) fn load_best_choices(&self) -> Result<Vec<PhotoId>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT photo_id FROM best_choice ORDER BY seq")
            .map_err(storage)?;
        stmt.query_map([], |row| row.get(0).map(PhotoId))
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)
    }

    pub(super) fn save_best_choice(&self, id: PhotoId, chosen: bool) -> Result<(), CatalogError> {
        let conn = self.conn();
        if chosen {
            conn.execute(
                "INSERT INTO best_choice (photo_id, seq)
                 VALUES (?1, (SELECT coalesce(max(seq), 0) + 1 FROM best_choice))
                 ON CONFLICT (photo_id) DO UPDATE SET seq = excluded.seq",
                params![id.0],
            )
        } else {
            conn.execute("DELETE FROM best_choice WHERE photo_id = ?1", params![id.0])
        }
        .map_err(storage)?;
        Ok(())
    }

    pub(super) fn save_scores(&self, scores: &[PhotoScore]) -> Result<(), CatalogError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(storage)?;
        tx.execute("DELETE FROM photo_score", []).map_err(storage)?;
        {
            let mut insert = tx
                .prepare(
                    "INSERT INTO photo_score
                        (photo_id, score, aesthetic, eyes_closed, faces, keeper, critique, reject_reason)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .map_err(storage)?;
            for s in scores {
                insert
                    .execute(params![
                        s.id.0,
                        f64::from(s.score),
                        s.aesthetic.map(f64::from),
                        s.eyes_closed,
                        s.faces,
                        s.keeper,
                        s.critique.map(f64::from),
                        s.reject.map(|r| r.as_str())
                    ])
                    .map_err(storage)?;
            }
        }
        tx.commit().map_err(storage)
    }

    /// Photos with `flag` (`pick` or `reject`).
    pub(super) fn load_flagged(&self, flag: &str) -> Result<Vec<PhotoId>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT photo_id FROM decision WHERE flag = ? ORDER BY photo_id")
            .map_err(storage)?;
        stmt.query_map([flag], |row| row.get(0).map(PhotoId))
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)
    }
}
