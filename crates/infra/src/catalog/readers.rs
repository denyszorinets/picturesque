//! Read-only connections for queries the interface waits on.
//!
//! The catalog has one writer connection behind a mutex. In WAL mode
//! SQLite lets readers run while a writer works, so timeline, facet and
//! statistics queries use a few read-only connections instead of queueing
//! behind import, analysis and critique writes.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use picturesque_app::ports::catalog::CatalogError;
use rusqlite::{Connection, OpenFlags};

use super::storage;

/// How many read connections a file catalog opens.
const READERS: usize = 3;

/// A fixed set of read-only connections to the catalog file.
#[derive(Debug)]
pub(super) struct Readers {
    conns: Vec<Mutex<Connection>>,
    next: AtomicUsize,
}

impl Readers {
    /// Opens the read connections. Call after the writer has opened and
    /// migrated the database, so the WAL files exist.
    pub(super) fn open(path: &Path) -> Result<Self, CatalogError> {
        let conns = (0..READERS)
            .map(|_| open_reader(path).map(Mutex::new))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            conns,
            next: AtomicUsize::new(0),
        })
    }

    /// A free read connection, or the next one in turn when all are busy.
    pub(super) fn get(&self) -> MutexGuard<'_, Connection> {
        for conn in &self.conns {
            if let Ok(guard) = conn.try_lock() {
                return guard;
            }
        }
        let i = self.next.fetch_add(1, Ordering::Relaxed) % self.conns.len();
        // A panic during a read leaves the connection usable.
        self.conns[i]
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn open_reader(path: &Path) -> Result<Connection, CatalogError> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| storage(format!("open {} for reading: {e}", path.display())))?;
    conn.pragma_update(None, "query_only", true)
        .map_err(storage)?;
    conn.busy_timeout(Duration::from_secs(5)).map_err(storage)?;
    Ok(conn)
}

/// Runs `f` inside one read transaction, so all its statements see the
/// same committed state.
pub(super) fn in_snapshot<T>(
    conn: &Connection,
    f: impl FnOnce(&Connection) -> Result<T, CatalogError>,
) -> Result<T, CatalogError> {
    let tx = conn.unchecked_transaction().map_err(storage)?;
    let result = f(&tx)?;
    // Nothing was written; ending the transaction only releases the snapshot.
    tx.rollback().map_err(storage)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc;

    use picturesque_app::ports::pipeline::{LogLevel, PipelineStore};

    use super::super::SqliteCatalog;

    fn messages(catalog: &SqliteCatalog) -> Vec<String> {
        catalog
            .log(LogLevel::Info, 10, None)
            .unwrap()
            .into_iter()
            .map(|e| e.message)
            .collect()
    }

    #[test]
    fn reads_do_not_wait_for_an_open_write() {
        let dir = tempfile::tempdir().unwrap();
        let catalog = Arc::new(SqliteCatalog::open(&dir.path().join("catalog.sqlite")).unwrap());
        catalog
            .append_log(LogLevel::Info, None, None, "committed")
            .unwrap();

        // Hold the writer inside an unfinished write transaction.
        let writer = catalog.conn();
        writer.execute_batch("BEGIN IMMEDIATE").unwrap();
        writer
            .execute(
                "INSERT INTO pipeline_log (level, message) VALUES ('info', 'pending')",
                [],
            )
            .unwrap();

        let (tx, rx) = mpsc::channel();
        let reader = Arc::clone(&catalog);
        std::thread::spawn(move || tx.send(messages(&reader)).unwrap());
        let seen = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the read waited for the writer");
        assert_eq!(seen, ["committed"]);

        writer.execute_batch("COMMIT").unwrap();
        drop(writer);
        assert_eq!(messages(&catalog), ["pending", "committed"]);
    }

    #[test]
    fn closing_the_catalog_removes_the_wal_files() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("catalog.sqlite");
        let catalog = SqliteCatalog::open(&db).unwrap();
        catalog
            .append_log(LogLevel::Info, None, None, "written")
            .unwrap();
        assert_eq!(messages(&catalog), ["written"]);
        drop(catalog);
        assert!(!dir.path().join("catalog.sqlite-wal").exists());
        assert!(!dir.path().join("catalog.sqlite-shm").exists());
        assert_eq!(messages(&SqliteCatalog::open(&db).unwrap()), ["written"]);
    }

    #[test]
    fn in_memory_catalog_reads_through_the_writer() {
        let catalog = SqliteCatalog::open_in_memory().unwrap();
        catalog
            .append_log(LogLevel::Warn, None, None, "only")
            .unwrap();
        assert_eq!(messages(&catalog), ["only"]);
    }
}
