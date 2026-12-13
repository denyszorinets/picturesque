//! People across the library on SQLite (ADR-0021), with their names and
//! merges (ADR-0022).

use picturesque_app::library::PhotoQuery;
use picturesque_app::ports::catalog::{AnalyzerId, CatalogError};
use picturesque_app::ports::people::{
    GroupedPhoto, PeopleStore, PersonFace, PersonId, PersonRecord, PersonSummary, PhotoPerson, Pin,
    SeedFaces, UngroupedPhoto,
};
use picturesque_core::people::{Assignment, FaceRect};
use picturesque_core::photo::PhotoId;
use rusqlite::types::Value;
use rusqlite::{OptionalExtension, params, params_from_iter};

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
            // The people the user named, pinned or merged stay.
            tx.execute_batch(
                "DELETE FROM person_scan; DELETE FROM person_face;
                 DELETE FROM person WHERE name IS NULL AND merged_into IS NULL
                   AND NOT EXISTS (SELECT 1 FROM person_pin pp WHERE pp.person_id = person.id)
                   AND NOT EXISTS (SELECT 1 FROM person m WHERE m.merged_into = person.id);",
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
                "SELECT a.photo_id, a.analyzed_at, a.result, s.photo_id IS NOT NULL
                 FROM analysis a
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
                    r.get::<_, bool>(3)?,
                ))
            })
            .map_err(storage)?;
        rows.map(|r| {
            let (photo, stamp, json, regrouped) = r.map_err(storage)?;
            Ok(UngroupedPhoto {
                photo,
                stamp,
                regrouped,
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

    fn seed_faces(
        &self,
        faces: AnalyzerId,
        people: &[PersonId],
    ) -> Result<Vec<SeedFaces>, CatalogError> {
        if people.is_empty() {
            return Ok(Vec::new());
        }
        let marks = vec!["?"; people.len()].join(", ");
        let sql = format!(
            "SELECT pf.photo_id, pf.face_index, pf.person_id, a.result
             FROM person_face pf
             JOIN person_scan s ON s.photo_id = pf.photo_id
             JOIN analysis a ON a.photo_id = pf.photo_id AND a.analyzer = ? AND a.version = ?
                            AND a.analyzed_at = s.stamp
             WHERE pf.seed AND pf.person_id IN ({marks})
             ORDER BY pf.photo_id, pf.face_index"
        );
        let mut values = vec![
            Value::Text(faces.name.to_owned()),
            Value::Integer(i64::from(faces.version)),
        ];
        values.extend(people.iter().map(|id| Value::Integer(*id)));
        self.read(|conn| {
            let mut stmt = conn.prepare(&sql).map_err(storage)?;
            let rows = stmt
                .query_map(params_from_iter(values.iter()), |r| {
                    Ok((
                        PhotoId(r.get(0)?),
                        r.get::<_, u32>(1)?,
                        r.get::<_, PersonId>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })
                .map_err(storage)?;
            let mut out: Vec<SeedFaces> = Vec::new();
            for row in rows {
                let (photo, face, person, json) = row.map_err(storage)?;
                match out.last_mut() {
                    Some(last) if last.photo == photo => last.faces.push((face, person)),
                    _ => out.push(SeedFaces {
                        photo,
                        faces: vec![(face, person)],
                        result: serde_json::from_str(&json).map_err(storage)?,
                    }),
                }
            }
            Ok(out)
        })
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
                 f AS (SELECT coalesce(pr.merged_into, pr.id) AS person_id, pf.photo_id,
                              min(pf.face_index) AS face,
                              (SELECT ps.score FROM photo_score ps WHERE ps.photo_id = pf.photo_id) AS score
                       FROM person_face pf JOIN m ON m.id = pf.photo_id
                       JOIN person pr ON pr.id = pf.person_id
                       GROUP BY 1, pf.photo_id),
                 r AS (SELECT person_id, photo_id, face,
                              count(*) OVER (PARTITION BY person_id) AS n,
                              row_number() OVER (PARTITION BY person_id
                                  ORDER BY score IS NULL, score DESC, photo_id) AS rn
                       FROM f)
                 SELECT person_id, n, photo_id, face,
                        (SELECT name FROM person WHERE id = r.person_id) FROM r
                 WHERE rn = 1 AND n >= ? ORDER BY n DESC, person_id LIMIT ?",
                where_sql(&clauses)
            );
            values.push(Value::Integer(i64::from(min_photos)));
            values.push(Value::Integer(i64::from(MAX_PEOPLE)));
            let mut stmt = conn.prepare(&sql).map_err(storage)?;
            stmt.query_map(params_from_iter(values.iter()), |r| {
                Ok(PersonSummary {
                    id: r.get(0)?,
                    name: r.get(4)?,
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

    fn photo_people(&self, photo: PhotoId) -> Result<Vec<PhotoPerson>, CatalogError> {
        self.read(|conn| {
            let mut stmt = conn
                .prepare_cached(
                    "WITH x AS (SELECT pf.face_index AS face,
                                       coalesce(pr.merged_into, pr.id) AS shown
                                FROM person_face pf JOIN person pr ON pr.id = pf.person_id
                                WHERE pf.photo_id = ?1)
                     SELECT x.face, x.shown, (SELECT name FROM person WHERE id = x.shown),
                            (SELECT count(DISTINCT o.photo_id) FROM person_face o
                             WHERE o.person_id IN (SELECT id FROM person
                                                   WHERE id = x.shown OR merged_into = x.shown))
                     FROM x ORDER BY x.face",
                )
                .map_err(storage)?;
            stmt.query_map([photo.0], |r| {
                Ok(PhotoPerson {
                    face: r.get(0)?,
                    person: r.get(1)?,
                    name: r.get(2)?,
                    photos: r.get(3)?,
                })
            })
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)
        })
    }

    fn person(&self, id: PersonId) -> Result<Option<PersonRecord>, CatalogError> {
        self.read(|conn| {
            conn.query_row(
                "SELECT id, name, merged_into FROM person WHERE id = ?1",
                [id],
                |r| {
                    Ok(PersonRecord {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        merged_into: r.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(storage)
        })
    }

    fn merged_into(&self, id: PersonId) -> Result<Vec<PersonId>, CatalogError> {
        self.read(|conn| {
            let mut stmt = conn
                .prepare_cached("SELECT id FROM person WHERE merged_into = ?1 ORDER BY id")
                .map_err(storage)?;
            stmt.query_map([id], |r| r.get(0))
                .map_err(storage)?
                .collect::<Result<_, _>>()
                .map_err(storage)
        })
    }

    fn set_person_name(&self, id: PersonId, name: Option<&str>) -> Result<(), CatalogError> {
        self.conn()
            .execute(
                "UPDATE person SET name = ?2 WHERE id = ?1",
                params![id, name],
            )
            .map_err(storage)?;
        Ok(())
    }

    fn merge_people(
        &self,
        into: PersonId,
        from: &[PersonId],
        name: Option<&str>,
    ) -> Result<(), CatalogError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(storage)?;
        {
            let mut merge = tx
                .prepare_cached(
                    "UPDATE person SET merged_into = ?1 WHERE id = ?2 OR merged_into = ?2",
                )
                .map_err(storage)?;
            for id in from {
                merge.execute(params![into, id]).map_err(storage)?;
            }
        }
        if let Some(name) = name {
            tx.execute(
                "UPDATE person SET name = ?2 WHERE id = ?1",
                params![into, name],
            )
            .map_err(storage)?;
        }
        tx.commit().map_err(storage)
    }

    fn unmerge_person(&self, id: PersonId) -> Result<(), CatalogError> {
        self.conn()
            .execute("UPDATE person SET merged_into = NULL WHERE id = ?1", [id])
            .map_err(storage)?;
        Ok(())
    }

    fn pins(&self) -> Result<Vec<Pin>, CatalogError> {
        self.read(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT photo_id, person_id, x, y, width, height FROM person_pin
                     ORDER BY photo_id, person_id, x, y",
                )
                .map_err(storage)?;
            stmt.query_map([], |r| {
                Ok(Pin {
                    photo: PhotoId(r.get(0)?),
                    person: r.get(1)?,
                    rect: FaceRect {
                        x: r.get::<_, f64>(2)? as f32,
                        y: r.get::<_, f64>(3)? as f32,
                        width: r.get::<_, f64>(4)? as f32,
                        height: r.get::<_, f64>(5)? as f32,
                    },
                })
            })
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)
        })
    }

    fn add_pins(&self, pins: &[Pin]) -> Result<(), CatalogError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(storage)?;
        {
            let mut insert = tx
                .prepare_cached(
                    "INSERT INTO person_pin (photo_id, person_id, x, y, width, height)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT (photo_id, x, y, width, height)
                     DO UPDATE SET person_id = excluded.person_id",
                )
                .map_err(storage)?;
            for pin in pins {
                let r = pin.rect;
                insert
                    .execute(params![
                        pin.photo.0,
                        pin.person,
                        f64::from(r.x),
                        f64::from(r.y),
                        f64::from(r.width),
                        f64::from(r.height)
                    ])
                    .map_err(storage)?;
            }
        }
        tx.commit().map_err(storage)
    }

    fn remove_pins(&self, person: PersonId) -> Result<(), CatalogError> {
        self.conn()
            .execute("DELETE FROM person_pin WHERE person_id = ?1", [person])
            .map_err(storage)?;
        Ok(())
    }
}
