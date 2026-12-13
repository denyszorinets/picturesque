//! SQLite implementation of the catalog ports (ADR-0004).

mod analysis;
mod migrations;
mod people;
mod photos;
mod pipeline;
mod query;
mod readers;
mod rejects;
mod series;
mod settings;
mod stats;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use picturesque_app::ports::catalog::CatalogError;
use rusqlite::Connection;

pub use migrations::LATEST_VERSION as SCHEMA_VERSION;

/// The catalog database. One writer connection behind a mutex: the catalog
/// is a local, single-user store and writes are short. A file catalog also
/// has read-only connections, so queries the interface waits on do not
/// queue behind background writes.
#[derive(Debug)]
pub struct SqliteCatalog {
    // Declared before `conn` so the readers close first: the writer, as the
    // last connection, then checkpoints and removes the WAL files.
    readers: Option<readers::Readers>,
    conn: Mutex<Connection>,
}

impl SqliteCatalog {
    /// Opens (creating if needed) the catalog at `path` and migrates it.
    pub fn open(path: &Path) -> Result<Self, CatalogError> {
        let conn =
            Connection::open(path).map_err(|e| storage(format!("open {}: {e}", path.display())))?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(storage)?;
        // A committed photo survives a power loss: originals may be deleted
        // on the strength of it (ADR-0017).
        conn.pragma_update(None, "synchronous", "FULL")
            .map_err(storage)?;
        let mut catalog = Self::init(conn)?;
        catalog.readers = Some(readers::Readers::open(path)?);
        Ok(catalog)
    }

    /// An empty in-memory catalog, for tests.
    pub fn open_in_memory() -> Result<Self, CatalogError> {
        Self::init(Connection::open_in_memory().map_err(storage)?)
    }

    fn init(mut conn: Connection) -> Result<Self, CatalogError> {
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(storage)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(storage)?;
        migrations::migrate(&mut conn).map_err(CatalogError::Storage)?;
        Ok(Self {
            readers: None,
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic while holding the lock leaves SQLite itself consistent
        // (transactions roll back on drop), so the poison flag is ignored.
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Runs the read-only `f` on a read connection (the writer for an
    /// in-memory catalog), in one snapshot of committed data.
    fn read<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, CatalogError>,
    ) -> Result<T, CatalogError> {
        match &self.readers {
            Some(readers) => readers::in_snapshot(&readers.get(), f),
            None => readers::in_snapshot(&self.conn(), f),
        }
    }

    /// Current schema version (`PRAGMA user_version`).
    pub fn schema_version(&self) -> Result<i64, CatalogError> {
        self.conn()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(storage)
    }
}

fn storage(e: impl std::fmt::Display) -> CatalogError {
    let message = e.to_string();
    // SQLITE_FULL's message; also what rusqlite shows for it.
    if message.contains("database or disk is full") {
        CatalogError::Full
    } else {
        CatalogError::Storage(message)
    }
}
