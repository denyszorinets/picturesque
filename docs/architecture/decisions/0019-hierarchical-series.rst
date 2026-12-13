ADR-0019: Hierarchical Series with Pose and Subject
===================================================

:Status: Accepted; extends the series grouping of
   :doc:`ADR-0006 <0006-local-ai-with-onnx-runtime>` and the analysis of
   :doc:`ADR-0011 <0011-resumable-background-analysis>`
:Date: 2026-12-04

Context
-------

A series is a flat run of photos at most 30 seconds apart that look alike.
A shoot of one scene with several people in changing poses, or a burst
mixing people and scenery, ends up as one series or is split by time alone,
and the best photo is ranked across frames that differ in pose or view
rather than in quality.

Constraints:

- Everything runs offline; a model must have a license compatible with
  GPL-3.0-or-later (hard rule 9).
- Photos not analyzed yet, or a missing model, must degrade grouping, never
  fail it.
- Analysis is background work, resumable and cancellable (ADR-0011).

Decision
--------

Series become a tree, and best-in-series is ranked per leaf.

.. code-block:: text

   Time group
   └─ Subject branch: Person | Animal | Other
      └─ Pose (Person and Animal only)
         └─ View angle
            └─ Camera settings   (leaf)

A ``best_choice`` wins within its leaf.

**Amendment (2026-12-09): one series per subject and person.** A time
group that mixed two people, or people and scenery, looked like one series
and mixed their photos. The time group is now only the first cut: its
photos are split by subject, and the people among them by person, and each
part is one series (one frame in the UI). The tree below the series is
unchanged. A person is told by a face signature, below.

**Time group.** Photos are walked in capture order; a group breaks on a gap
longer than ``group_gap_seconds`` (default 600) or, when both photos have
GPS, a jump larger than ``gps_jump_m`` (default 200 m). A group has at
least two photos; photos without a capture date are never grouped. The old
``max_gap_seconds`` (30 s) stays in saved settings but is ignored.

**Subject.**

- *Person*: an RTMO person box with score >= 0.5 covering >= 5% of the
  frame, or a YuNet face >= 40 px.
- *Animal*: CLIP zero-shot over the stored image embedding with the fixed
  prompts person, animal, dog, cat, bird, horse, car, street, landscape,
  building, food, object. The summed softmax of the animal prompts (animal,
  dog, cat, bird, horse) must be >= 0.5 and beat person.
- *Other*: everything else. Photos not analyzed yet, or a missing CLIP text
  model, are Other.

There is no user subject override in v1.

**Person.** SFace (OpenCV Zoo, 112x112 ONNX, 128-d, Apache-2.0, 38.7 MB)
is added to the ``faces`` model (version 2, so one download covers the face
models). The face mesh already computed for the eyes gives the five
alignment points (eye centres, nose tip, mouth corners); the face is
aligned to SFace's template and its signature stored next to the face in
the ``faces`` analysis (analyzer version 3). The main person's face is the
largest face that holds one of the person's nose, eye or ear keypoints, so
a bystander's face is not taken for them. Two photos show one person when
the cosine similarity of their signatures is >= 0.363 (the threshold OpenCV
documents), directly or through a chain of photos; a photo without a
signature (no face, face under 40 px, back turned) stays with the photo
before it. People are numbered by first appearance. On the four face
fixtures different people scored 0.03-0.23 and a mirrored, rescaled copy
of one photo 0.87. There is no user correction for people yet, and the
photos of one person are not joined across time groups. Library-wide
people are :doc:`ADR-0021 <0021-library-wide-people>`; series still use
their own 0.363 single-link within a branch.

**Pose, person.** RTMO-s body7 (640x640 ONNX, OpenMMLab, Apache-2.0), a
one-stage multi-person COCO-17 keypoint model. The subject is the largest
person with score >= 0.5 and at least 6 keypoints with score >= 0.3. The
signature is 8 joint angles (elbows, shoulders, hips, knees) plus torso
tilt, each with a visibility bit. The distance of two signatures is the
mean absolute angle difference over shared joints, with at least 4 shared
joints required. Clustering is greedy in capture order against the last 3
members of each pose: a photo joins the first pose within ``pose_max_deg``
(default 25) and otherwise starts a new pose. Poses are labelled Pose 1..n
per branch by first appearance.

**Pose, animal (v1).** No keypoints: no license-clean animal pose model has
been verified, and the AP-10K and APT-36K dataset terms are unchecked. As a
stand-in, poses are clusters of CLIP embeddings at cosine >= 0.92 (to be
calibrated), and the animal View level is a single bucket. Real animal
keypoints are deferred to a future ADR.

**View.**

- Person: face yaw (the line between the cheek points 234 and 454 of the
  face mesh, out of the image plane in 3D; nose tip against the cheeks
  until ``faces`` version 4; face >= 40 px), otherwise body yaw from keypoints. Sorted yaws
  are split at gaps larger than ``view_max_yaw_deg`` (default 30).
- Other: greedy, non-contiguous clustering by CLIP cosine >= 0.87 or
  perceptual-hash distance <= ``max_distance``.

**Camera settings.** Key: focal length rounded to mm, f-number and shutter
speed snapped to 1/3 stop. ISO is excluded because of auto-ISO. Tag format
``45mm f/4 1/250``, omitting missing parts.

**Edits.** ``series_edit`` gains a ``level`` (``group`` or ``pose``). Group
split and join act on the time-group frame boundary. Existing rows migrate
as level ``group`` and therefore change meaning, from a 30 s boundary to the
wider frame. Pose split and join are ignored on Other photos. View and
camera-settings levels take no edits in v1.

**Storage.** Migration ``0022_series_hierarchy.sql``:

- ``series_edit`` is rebuilt with ``(photo_id, level, kind)`` and primary
  key ``(photo_id, level)``.
- ``series_member`` gains ``leaf_id``, ``pose`` (NULL for none), ``view``,
  ``settings_tag``, ``group_start`` and ``subject`` (``person``,
  ``animal`` or ``other``), and an index on ``(leaf_id, rank)``.
- Pose results are stored in the generic ``analysis`` table as analyzer
  ``pose``, version 1.
- ``FaceAnalyzer`` v2 adds yaw; the stale marking re-runs faces in the
  background (ADR-0011).

**Settings.** ``group_gap_seconds``, ``gps_jump_m``, ``pose_max_deg`` and
``view_max_yaw_deg`` under ``series``, and the ``ai.pose`` toggle.

**UI.** Collapsible group frames; branch sub-headers ("People · Pose 1",
"Scene"); a "Pose N" chip and the settings tag on tiles (no filter or
shadow, WebKitGTK); pose keys Shift+S and Shift+J.

Alternatives considered
-----------------------

- **MoveNet:** single person only.
- **RTMPose:** needs a separate person detector.
- **YOLO-pose:** AGPL, incompatible with the project's license policy.

Consequences
------------

- Background analysis takes longer for the pose model; the ``ai.pose``
  toggle turns it off.
- Zero-shot subject misclassification cannot be corrected in v1.
- Query ordering, cursors and paging of the series timeline change, since
  photos are ordered by leaf.
- Existing group corrections change meaning (see Edits).
- Animal poses are only a visual-similarity approximation until a future
  ADR adopts a verified model.
