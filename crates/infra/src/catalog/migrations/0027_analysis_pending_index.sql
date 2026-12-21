-- Which photos still need analysis (#345). Each `analysis` row carries a
-- large JSON result stored with its key, so checking `version` and `stale`
-- through the primary key read every result and made each "what is next?"
-- query slower as the library grew. This index holds only the small
-- columns the query needs; the query names it (`INDEXED BY`) because
-- SQLite's planner otherwise ignores it.
CREATE INDEX analysis_pending ON analysis (photo_id, analyzer, version, stale);
