//! `SettingsStore` on SQLite: the settings document under one key.

use picturesque_app::ports::catalog::CatalogError;
use picturesque_app::ports::settings::{SettingsStore, TasteExample};
use picturesque_app::settings::Settings;
use picturesque_core::clip::Embedding;
use picturesque_core::hash::ContentHash;
use rusqlite::{OptionalExtension, params};

use super::{SqliteCatalog, storage};

const KEY: &str = "settings";

impl SettingsStore for SqliteCatalog {
    fn load_settings(&self) -> Result<Settings, CatalogError> {
        let json: Option<String> = self
            .conn()
            .query_row("SELECT value FROM setting WHERE key = ?1", [KEY], |row| {
                row.get(0)
            })
            .optional()
            .map_err(storage)?;
        match json {
            None => Ok(Settings::default()),
            Some(json) => serde_json::from_str(&json)
                .map_err(|e| storage(format!("stored settings are invalid: {e}"))),
        }
    }

    fn save_settings(&self, settings: &Settings) -> Result<(), CatalogError> {
        let json = serde_json::to_string(settings).map_err(storage)?;
        self.conn()
            .execute(
                "INSERT INTO setting (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [KEY, json.as_str()],
            )
            .map_err(storage)?;
        Ok(())
    }

    fn taste_examples(&self) -> Result<Vec<TasteExample>, CatalogError> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT hash, embedding, picked, captured FROM taste_example")
            .map_err(storage)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, [u8; 32]>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            })
            .map_err(storage)?;
        let mut examples = Vec::new();
        for row in rows {
            let (hash, embedding, picked, captured) = row.map_err(storage)?;
            // An example nobody can read any more (another model's
            // embedding format) is skipped, not an error.
            if let Some(embedding) = Embedding::decode(&embedding) {
                examples.push(TasteExample {
                    hash: ContentHash::from_bytes(hash),
                    embedding,
                    picked,
                    captured,
                });
            }
        }
        Ok(examples)
    }

    fn sync_taste_examples(
        &self,
        examples: &[TasteExample],
        forget: &[ContentHash],
    ) -> Result<(), CatalogError> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(storage)?;
        for e in examples {
            tx.execute(
                "INSERT INTO taste_example (hash, embedding, picked, captured)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (hash) DO UPDATE SET
                    embedding = excluded.embedding,
                    picked = excluded.picked,
                    captured = excluded.captured",
                params![
                    e.hash.as_bytes().as_slice(),
                    e.embedding.encode(),
                    e.picked,
                    e.captured
                ],
            )
            .map_err(storage)?;
        }
        for hash in forget {
            tx.execute(
                "DELETE FROM taste_example WHERE hash = ?1",
                params![hash.as_bytes().as_slice()],
            )
            .map_err(storage)?;
        }
        tx.commit().map_err(storage)
    }
}
