//! People across the library on SQLite (ADR-0021).

use picturesque_app::library::PhotoQuery;
use picturesque_app::ports::catalog::{AnalyzerId, CatalogError};
use picturesque_app::ports::people::{
    GroupedPhoto, PeopleStore, PersonFace, PersonId, PersonSummary, UngroupedPhoto,
};
use picturesque_core::people::Assignment;
use picturesque_core::photo::PhotoId;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter};

use super::query::{FROM, filters, where_sql};
use super::{SqliteCatalog, storage};

/// At most this many people are listed for a filter.
const MAX_PEOPLE: u32 = 200;

impl PeopleStore for SqliteCatalog {
    fn reset_people(&self, version: u32) -> Result<bool, CatalogError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(storage)?;
        let stale: bool = tx
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM person_scan WHERE version <> ?1)",
                [version],
                |r| r.get(0),
            )
            .map_err(storage)?;
        if stale {
            tx.execute_batch(
                "DELETE FROM person_scan; DELETE FROM person_face; DELETE FROM person;",
            )
            .map_err(storage)?;
        }
        tx.commit().map_err(storage)?;
        Ok(stale)
    }

    fn ungrouped_photos(
        &self,
        faces: AnalyzerId,
        limit: usize,
    ) -> Result<Vec<UngroupedPhoto>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare_cached(
                "SELECT a.photo_id, a.analyzed_at, a.result FROM analysis a
                 LEFT JOIN person_scan s ON s.photo_id = a.photo_id
                 WHERE a.analyzer = ?1 AND a.version = ?2
                   AND (s.stamp IS NULL OR s.stamp <> a.analyzed_at)
                 ORDER BY a.photo_id LIMIT ?3",
            )
            .map_err(storage)?;
        let rows = stmt
            .query_map(params![faces.name, faces.version, limit as i64], |r| {
                Ok((
                    PhotoId(r.get(0)?),
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(storage)?;
        rows.map(|r| {
            let (photo, stamp, json) = r.map_err(storage)?;
            Ok(UngroupedPhoto {
                photo,
                stamp,
                result: serde_json::from_str(&json).map_err(storage)?,
            })
        })
        .collect()
    }

    fn person_faces(&self) -> Result<Vec<PersonFace>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare(
                "SELECT photo_id, face_index, person_id, seed FROM person_face
                 ORDER BY photo_id, face_index",
            )
            .map_err(storage)?;
        stmt.query_map([], |r| {
            Ok(PersonFace {
                photo: PhotoId(r.get(0)?),
                face: r.get(1)?,
                person: r.get(2)?,
                seed: r.get(3)?,
            })
        })
        .map_err(storage)?
        .collect::<Result<_, _>>()
        .map_err(storage)
    }

    fn record_people(
        &self,
        version: u32,
        photos: &[GroupedPhoto],
    ) -> Result<Vec<PersonId>, CatalogError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(storage)?;
        let mut created: Vec<PersonId> = Vec::new();
        {
            let mut forget = tx
                .prepare_cached("DELETE FROM person_face WHERE photo_id = ?1")
                .map_err(storage)?;
            let mut insert = tx
                .prepare_cached(
                    "INSERT INTO person_face (photo_id, face_index, person_id, seed)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(storage)?;
            let mut scan = tx
                .prepare_cached(
                    "INSERT INTO person_scan (photo_id, stamp, version) VALUES (?1, ?2, ?3)
                     ON CONFLICT (photo_id) DO UPDATE SET stamp = excluded.stamp,
                                                          version = excluded.version",
                )
                .map_err(storage)?;
            for photo in photos {
                forget.execute([photo.photo.0]).map_err(storage)?;
                for face in &photo.faces {
                    let person = match face.person {
                        Assignment::Existing(id) => id,
                        Assignment::New(k) => {
                            while created.len() <= k {
                                tx.execute("INSERT INTO person DEFAULT VALUES", [])
                                    .map_err(storage)?;
                                created.push(tx.last_insert_rowid());
                            }
                            created[k]
                        }
                    };
                    insert
                        .execute(params![photo.photo.0, face.face, person, face.seed])
                        .map_err(storage)?;
                }
                scan.execute(params![photo.photo.0, photo.stamp, version])
                    .map_err(storage)?;
            }
        }
        tx.execute(
            "DELETE FROM person WHERE NOT EXISTS
                 (SELECT 1 FROM person_face pf WHERE pf.person_id = person.id)",
            [],
        )
        .map_err(storage)?;
        tx.commit().map_err(storage)?;
        Ok(created)
    }

    fn people(
        &self,
        filter: Option<&PhotoQuery>,
        min_photos: u32,
    ) -> Result<Vec<PersonSummary>, CatalogError> {
        // Every matching photo counts, not just the shown page or the best
        // of each series.
        let query = PhotoQuery {
            collapse_series: None,
            expanded_series: None,
            cursor: None,
            limit: None,
            sort: None,
            ..filter.cloned().unwrap_or_default()
        };
        self.read(|conn| {
            let (clauses, mut values) = filters(conn, &query)?;
            let sql = format!(
                "WITH m AS (SELECT p.id {FROM} {}),
                 f AS (SELECT pf.person_id, pf.photo_id, min(pf.face_index) AS face,
                              (SELECT ps.score FROM photo_score ps WHERE ps.photo_id = pf.photo_id) AS score
                       FROM person_face pf JOIN m ON m.id = pf.photo_id
                       GROUP BY pf.person_id, pf.photo_id),
                 r AS (SELECT person_id, photo_id, face,
                              count(*) OVER (PARTITION BY person_id) AS n,
                              row_number() OVER (PARTITION BY person_id
                                  ORDER BY score IS NULL, score DESC, photo_id) AS rn
                       FROM f)
                 SELECT person_id, n, photo_id, face FROM r
                 WHERE rn = 1 AND n >= ? ORDER BY n DESC, person_id LIMIT ?",
                where_sql(&clauses)
            );
            values.push(Value::Integer(i64::from(min_photos)));
            values.push(Value::Integer(i64::from(MAX_PEOPLE)));
            let mut stmt = conn.prepare(&sql).map_err(storage)?;
            stmt.query_map(params_from_iter(values.iter()), |r| {
                Ok(PersonSummary {
                    id: r.get(0)?,
                    photos: r.get(1)?,
                    best_photo: PhotoId(r.get(2)?),
                    best_face: r.get(3)?,
                })
            })
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)
        })
    }

    fn photo_people(&self, photo: PhotoId) -> Result<Vec<(u32, PersonId, u32)>, CatalogError> {
        self.read(|conn| {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT pf.face_index, pf.person_id,
                            (SELECT count(DISTINCT o.photo_id) FROM person_face o
                             WHERE o.person_id = pf.person_id)
                     FROM person_face pf WHERE pf.photo_id = ?1 ORDER BY pf.face_index",
                )
                .map_err(storage)?;
            stmt.query_map([photo.0], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(storage)?
                .collect::<Result<_, _>>()
                .map_err(storage)
        })
    }
}
