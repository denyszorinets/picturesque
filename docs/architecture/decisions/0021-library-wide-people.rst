ADR-0021: Library-wide People
=============================

:Status: Accepted; extends the face signatures of
   :doc:`ADR-0019 <0019-hierarchical-series>` and the background analysis
   of :doc:`ADR-0011 <0011-resumable-background-analysis>`
:Date: 2026-12-11

Context
-------

Series tell people apart only inside one time group
(:doc:`ADR-0019 <0019-hierarchical-series>`). Users want to browse the
whole library by person: see who is in the photos on screen, and show all
photos of one person.

Constraints:

- Everything runs offline; signatures never leave the device.
- Grouping is background work, resumable and cancellable (ADR-0011).
- The library grows by import; adding photos must not regroup everything,
  and a person should keep its id so names can be attached later.
- Faces differ in quality: small, soft or turned faces give unreliable
  signatures.

Decision
--------

Faces of the ``faces`` analysis (SFace signatures) are grouped into
**people** by online centroid assignment.

**Assignment.** Faces are taken in (photo id, face index) order. A person's
centroid is the sum of the unit signatures of its seed faces. A face joins
the person whose centroid it is most similar to (cosine) when the
similarity reaches the threshold of its grade; ties go to the lowest person
key. A seed face that joins nobody starts a new person.

.. list-table::
   :header-rows: 1

   * - Grade
     - Qualifies when
     - Joins at
     - Effect
   * - Seed
     - longer side >= 0.0625 of the photo's side, detector score >= 0.7,
       and \|yaw\| <= 45 degrees when yaw is known (40 until
       ``PEOPLE_REVISION`` 2, when yaw was still overestimated)
     - ``PERSON_JOIN`` 0.45
     - may start a person; moves the centroid
   * - Attach
     - any other face with a signature
     - ``PERSON_ATTACH`` 0.55
     - never starts a person, never moves a centroid

**Listing.** A person is listed once it appears in at least 2 photos.
Person ids are ``AUTOINCREMENT`` and never reused, so a name can be
attached later without a clash.

**Versioning.** ``PEOPLE_VERSION`` is the faces analyzer version * 100 plus
``PEOPLE_REVISION``. When it changes, every grouping is wiped and made
again.

**Incremental grouping.** ``person_scan`` stores, per photo, the
``analyzed_at`` of the faces analysis it was grouped from. Photos without a
current stamp are grouped; a reanalysed photo is regrouped alone and the
assignments of other photos are kept. Stable ids are preferred over a
globally optimal grouping.

**Service.** ``PeopleService`` runs in the background after
``AnalysisProgress``, debounced like series. It handles chunks of 500
photos, may stop between chunks, and resumes from ``person_scan``. It keeps
the centroids in memory, loaded at the first run from the stored seed faces
and the faces analysis results. Centroids are not stored. When a chunk holds
a reanalysed photo, the centroids are loaded again without that photo's old
faces first, so a long session groups as a restart would. A person whose
photos were all deleted keeps its row: faces can join it again, and it is
not listed without photos.

Alternatives Considered
-----------------------

- **Single-link at 0.363** (as series use inside a time group). Chains
  across a library: A looks like B, B like C, and everyone ends up in one
  person.
- **HDBSCAN or other batch clustering.** Not incremental; every import
  would regroup the library and renumber people.
- **Stored centroids.** They drift when photos are deleted and must be
  repaired; recomputing from seed faces at load is exact.
- **A ``best_per_person`` query flag.** Not needed: ``people`` returns the
  best photo of each person.

Decision Criteria
-----------------

- No chaining across the library.
- Incremental and deterministic; a rebuild gives the same people as
  incremental grouping.
- Stable person ids.
- Low-quality faces must not distort people.
- No schema or API beyond what browsing needs.

Rationale
---------

Comparing with a centroid rather than with single faces keeps a chain of
look-alikes from merging people. Letting only good views move centroids and
start people keeps blurred or turned faces from creating phantom people,
while a stricter attach threshold still lets them be found under a person.
Fixed order and lowest-key tie breaking make results reproducible.

Consequences
------------

Positive
~~~~~~~~

- The library can be browsed and filtered by person, and the loupe shows
  who is in a photo.
- Adding photos only groups the new ones.
- Ids are stable across imports.

Negative
~~~~~~~~

- Photos of a person are only as stable as the first assignments: later
  evidence does not move earlier faces.
- A regroup after a version change renumbers people.

Risks
~~~~~

- The thresholds (0.45, 0.55 and the seed rules) are not validated on real
  libraries; one person may be split into several.
- Naming and merging, and keeping names across a regroup, are addressed
  by :doc:`ADR-0022 <0022-naming-and-merging-people>`.

Follow-up
~~~~~~~~~

- Naming and merging people, and a plan to keep names across a regroup:
  done in :doc:`ADR-0022 <0022-naming-and-merging-people>`.
- Calibrate the thresholds on real libraries: measured with
  :doc:`/development/people-thresholds` (issue #335); new values still open.
- Issues #340 and #341 (0.2.1): faces analyzer version 4 measures yaw from
  the 3D cheek line (the old nose-based formula read a 30° turn as about
  56° and saturated at 90°, so frontal but tilted faces never seeded) and
  drops animal faces the face mesh does not confirm; ``PEOPLE_REVISION`` 2
  raises the seed yaw limit to 45 degrees. On the demo library the four
  portrait sessions now give four people and the foxes none.

Validation
----------

On the four real-face fixtures (different people, cross-similarity
0.03-0.23) grouping gives four people. Table tests in ``core`` check that
there is no chaining, that attach faces never start people, that
incremental grouping equals a rebuild, and that results are deterministic.

References
----------

- :doc:`0019-hierarchical-series`
- :doc:`0011-resumable-background-analysis`
- :doc:`/architecture/data`
- :doc:`/features/ai`
