-- Media files of rejects deleted for good (ADR-0018). Only the content hash
-- is kept, so the same file is skipped as a duplicate when it is imported
-- again; nothing else about the photo survives.

CREATE TABLE deleted_media (
    hash       BLOB PRIMARY KEY CHECK (length(hash) = 32),
    size       INTEGER NOT NULL CHECK (size >= 0),
    name       TEXT NOT NULL,
    deleted_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) WITHOUT ROWID;
