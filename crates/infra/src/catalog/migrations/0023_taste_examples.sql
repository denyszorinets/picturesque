-- The picks and rejects the personal taste model learns from, kept in the
-- main catalog so every folder session and the library learn from all of
-- them (#298). Keyed by the photo's content hash, so the same file in two
-- catalogs is one example. Only the embedding is kept: no path, no name.

CREATE TABLE taste_example (
    hash      BLOB PRIMARY KEY CHECK (length(hash) = 32),
    embedding TEXT NOT NULL,
    picked    INTEGER NOT NULL CHECK (picked IN (0, 1)),
    -- Local capture time, seconds since the Unix epoch; orders the examples.
    captured  INTEGER
) WITHOUT ROWID;
