-- People across the library (#313, ADR-0021): faces grouped by their SFace
-- signatures. Derived from the `faces` analysis and regrouped whole when
-- the grouping rules or the analyzer change; never a user decision yet.

-- A person. Ids are never reused, so names can be attached later.
CREATE TABLE person (
    id INTEGER PRIMARY KEY AUTOINCREMENT
);

-- The person of one face (its index in the faces analysis result). `seed`
-- marks a good view of the face, which shapes the person's centroid.
CREATE TABLE person_face (
    photo_id   INTEGER NOT NULL REFERENCES photo (id) ON DELETE CASCADE,
    face_index INTEGER NOT NULL,
    person_id  INTEGER NOT NULL REFERENCES person (id) ON DELETE CASCADE,
    seed       INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (photo_id, face_index)
) WITHOUT ROWID;

CREATE INDEX person_face_person ON person_face (person_id, photo_id);

-- Which faces analysis each photo was grouped from (its `analyzed_at`) and
-- under which grouping version, so grouping resumes where it stopped.
CREATE TABLE person_scan (
    photo_id INTEGER PRIMARY KEY REFERENCES photo (id) ON DELETE CASCADE,
    stamp    TEXT NOT NULL,
    version  INTEGER NOT NULL
);
