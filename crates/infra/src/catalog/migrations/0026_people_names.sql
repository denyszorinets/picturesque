-- Naming and merging people (#333, ADR-0022). These are the user's
-- decisions: unlike the grouping of 0025 they survive a regroup.

-- A person's name, and the person it was merged into (reads show that
-- person; clearing it undoes the merge).
ALTER TABLE person ADD COLUMN name TEXT;
ALTER TABLE person ADD COLUMN merged_into INTEGER REFERENCES person (id) ON DELETE SET NULL;

CREATE INDEX person_merged_into ON person (merged_into) WHERE merged_into IS NOT NULL;

-- A face the user tied to a person by naming or merging, stored by its box
-- (fractions of the photo) so it is found again after a new faces analysis.
CREATE TABLE person_pin (
    photo_id  INTEGER NOT NULL REFERENCES photo (id) ON DELETE CASCADE,
    person_id INTEGER NOT NULL REFERENCES person (id) ON DELETE CASCADE,
    x         REAL NOT NULL,
    y         REAL NOT NULL,
    width     REAL NOT NULL,
    height    REAL NOT NULL,
    PRIMARY KEY (photo_id, x, y, width, height)
) WITHOUT ROWID;

CREATE INDEX person_pin_person ON person_pin (person_id);
