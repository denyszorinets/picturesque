-- Hierarchical series (docs/architecture/decisions/0019-hierarchical-series.rst).
-- `series_member.series_id` is now a time group's id (its first photo);
-- each group splits into leaves (subject, pose, view, camera settings),
-- identified by `leaf_id`, within which `rank` and `best` apply. All
-- columns are derived and rewritten whenever series are recomputed.

ALTER TABLE series_member ADD COLUMN leaf_id INTEGER NOT NULL DEFAULT 0;
-- 'person', 'animal' or 'other'.
ALTER TABLE series_member ADD COLUMN subject TEXT NOT NULL DEFAULT 'other'
    CHECK (subject IN ('person', 'animal', 'other'));
-- NULL for subjects without poses.
ALTER TABLE series_member ADD COLUMN pose INTEGER;
ALTER TABLE series_member ADD COLUMN view INTEGER NOT NULL DEFAULT 1;
ALTER TABLE series_member ADD COLUMN settings_tag TEXT NOT NULL DEFAULT '';
-- Local capture time of the group's first photo, for ordering.
ALTER TABLE series_member ADD COLUMN group_start TEXT;

-- Until the next recompute every old series is one leaf of its own group.
UPDATE series_member SET leaf_id = series_id;

CREATE INDEX series_member_leaf ON series_member (leaf_id, rank);

-- Corrections now have a level: the time-group boundary or the pose
-- boundary. Existing rows keep their meaning as group-level corrections.
CREATE TABLE series_edit_new (
    photo_id    INTEGER NOT NULL REFERENCES photo (id) ON DELETE CASCADE,
    level       TEXT NOT NULL CHECK (level IN ('group', 'pose')),
    kind        TEXT NOT NULL CHECK (kind IN ('split', 'join')),
    PRIMARY KEY (photo_id, level)
);
INSERT INTO series_edit_new (photo_id, level, kind)
    SELECT photo_id, 'group', kind FROM series_edit;
DROP TABLE series_edit;
ALTER TABLE series_edit_new RENAME TO series_edit;
