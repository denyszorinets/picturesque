ADR-0022: Naming and Merging People
===================================

:Status: Accepted; extends :doc:`ADR-0021 <0021-library-wide-people>`
:Date: 2026-12-12

Context
-------

People are grouped automatically (:doc:`ADR-0021 <0021-library-wide-people>`).
Users want to name them and to merge people that grouping split. These
decisions must outlive a regroup (a version change renumbers people) and a
new faces analysis (face indexes and boxes change), and a merge must be
undoable.

Decision
--------

**Schema** (migration 0026). ``person.name``; ``person.merged_into``
(``ON DELETE SET NULL``, partial index); table ``person_pin`` (``photo_id``,
``person_id``, ``x``, ``y``, ``width``, ``height``; primary key photo and
box; rows cascade).

**Pins store the face box, not the face index.** A pin holds the current
face with the best IoU of at least 0.5 (``PIN_MIN_IOU``), matched greedily
best-overlap-first, one face per pin. The same rule applies after a
rules-only regroup (IoU 1) and after a new faces analyzer.

**What is pinned.** Only seed faces. Naming pins the person's current seed
faces and those of the people merged into it. Merging pins the seeds of
every person involved, each to its own id. Clearing a name removes the pins
only of a person not involved in a merge.

**Grouping.** Grouping never moves a pinned face: it goes to the pin's
person as a seed, without assignment. Centroids are loaded from the stored
seed faces plus the faces pins hold in the current analysis (the pin wins),
in photo and face order. After a reset the named and merged people are
therefore seeded before online grouping and keep their ids. Grouping that
resumes after a stop equals an uninterrupted run with the same pins; after a
reset, unpinned faces may be grouped differently than before, since the
pinned faces now shape their people from the start. A running service loads
the centroids again when a pinned photo's current analysis arrives after the
load, as after a new faces analyzer, so it groups as a restart would. Only
seed faces of photos grouped from their current analysis are pinned: an
older face index may point at another face.

**Merge is a redirect.** ``from.merged_into = into``; ``person_face`` is
untouched. It is one level deep: merging into C re-points the people merged
into the merged person. Merged people keep their own centroids (two
prototypes). Reads (people list, photo people, person filter) resolve
``coalesce(merged_into, id)``; a stale id resolves to the shown person.
Undo is ``unmerge_person``, which clears ``merged_into``; the person shows
its own name again. A name ``into`` took from ``from`` stays with ``into``. Merging into a person that is itself merged is refused.
``into`` keeps its name, else takes the first name found in ``from``.

**Reset.** ``reset_people`` keeps person rows that have a name, a pin, a
``merged_into`` or people merged into them, and deletes the rest with
``person_face`` and ``person_scan``.

**Commands.** ``rename_person { id, name: string | null }`` (trimmed, blank
clears, at most 100 characters, names not unique; a merged id renames the
shown person), ``merge_people { into, from: number[] }`` and
``unmerge_person { id }``. All return ``null``. Errors are ``NotFound`` for
unknown ids and ``InvalidArguments`` otherwise. ``PersonView`` and
``FacePerson`` gain ``name: string | null``. There is no new event; the UI
refetches.

**Not decided.** Names in XMP (MWG regions), a name search filter,
splitting a person or removing a face from a person, and threshold changes
(issue #335).

Alternatives Considered
-----------------------

- **Storing ``face_index`` in pins.** Breaks when the analyzer changes.
- **Rewriting ``person_face`` on merge.** No undo.
- **Combining centroids on merge.** Loses the merged person for undo.
- **Pinning every face.** Freezes wrong attach faces.
- **Matching old to new people by majority overlap.** Less deterministic.

Consequences
------------

Positive
~~~~~~~~

- Names and merges survive a regroup and a new faces analysis.
- Merges are cheap and undoable; ids stay stable.

Negative
~~~~~~~~

- A face that moved by more than the IoU limit loses its pin.
- Merged people stay as rows and as extra centroids.
- Decisions do not wait for the background grouping. A decision made while
  a version change resets the people may fail with an internal error; it
  changes nothing and can be repeated.

Validation
----------

``core`` table tests cover IoU and matching. ``app`` tests check that a name
survives a version reset and a new analysis with shifted boxes, that pinned
faces seed the person before earlier photos are grouped, that a running
service finds pinned faces analyzed after its load, that naming skips faces
of a newer analysis, that clearing a
name lets the person go, that merge and unmerge round trip and survive a
reset, and the API errors. ``infra`` tests cover merged reads, filtering by
any id of a group, a reset that keeps user-touched people, pin replacement
and cascade, and that seed faces come only from the analysis grouped.
