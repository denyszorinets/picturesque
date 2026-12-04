ADR-0018: Permanently Deleting Rejects
======================================

:Status: Accepted; amends
   :doc:`ADR-0008 <0008-non-destructive-verified-import>` (deleted files
   count in duplicate detection); relates to
   :doc:`ADR-0014 <0014-optional-source-deletion>` and
   :doc:`ADR-0017 <0017-delete-originals-after-import>`
:Date: 2026-12-04

Context
-------

Rejects can be moved to ``_Rejected`` but never leave the disk, so users
delete that folder by hand. That leaves catalog rows pointing at nothing,
and importing the card again would bring the same rejects back as new
photos.

Constraints:

- Losing a wanted photo is the worst possible failure.
- A library folder on an unmounted disk must not look like "everything is
  gone".
- Background work stays resumable and cancellable (ADR-0011, ADR-0012).

Decision
--------

Picturesque can permanently delete every photo flagged reject, only when
the user asks.

- **Button and dialog.** **Delete rejects…** in the library toolbar
  (hidden in folder sessions) deletes every rejected photo, in place or in
  ``_Rejected``, from disk and catalog. The dialog shows photos, files and
  bytes and says deletion is permanent, with no undo. Permanent, not to
  the trash.
- **Commands.** ``plan_delete_rejects``, ``delete_rejects``
  (``expected_photos``; refused with "rejects changed" if the count
  differs; only the count is compared, since sidecar writes change
  bytes), ``delete_rejects_status``, ``cancel_delete_rejects`` (checked
  between photos) and ``forget_deleted_rejects``. The run is a background
  job reporting ``reject_delete_progress``.
- **Refused for the whole run:** a folder session or a folder culled in
  place (use Clear folder, ADR-0014), no library folder, a library folder
  that cannot be read, and another move or delete of rejects running
  (shared lock with ``move_rejects``, which now fails fast with "being
  moved or deleted").
- **Verified per photo, right before deleting.** The photo must still be
  a reject; every path must be relative with no ``..``; each existing
  media file must match the catalog size and BLAKE3 hash, otherwise the
  whole photo stays and is reported. Sidecars (library copies, written or imported) are
  deleted without a hash check.
- **Order.** Media files, then sidecars, then one transaction inserts the
  tombstones and deletes the photo row (foreign keys cascade: asset,
  decision, analysis, series_member, best_choice, photo_score,
  reject_move, copy_record; ``import_job.photo_id`` becomes NULL), then
  cached thumbnails are evicted. Files already missing count as ``gone``
  and the photo is still removed. A crash between files and catalog is
  finished by the next run. Series are recomputed afterwards.
- **Tombstones.** Migration ``0021_deleted_rejects.sql`` adds
  ``deleted_media`` (``hash`` BLOB primary key of 32 bytes, ``size``,
  ``name``, ``deleted_at``), for media files only. Import duplicate
  detection includes it: sizes are unioned, and a hash hit after the
  library lookup finds nothing ends the job as ``Duplicate`` with
  ``photo_id`` NULL and the message "<name> was deleted as a reject on
  <date>". Such a job has no library copy, so ADR-0017 never deletes its
  source file (``cleanup_candidates`` requires ``photo_id`` NOT NULL),
  also in ``immediately`` mode.
- **Forget.** ``forget_deleted_rejects`` empties ``deleted_media``,
  requeues Duplicate jobs with NULL ``photo_id``, resets cached sizes,
  wakes the worker and returns how many files were remembered. Settings
  shows "N deleted files are remembered" with **Forget**.
- **Accepted limits.** No symlink resolution (the port has no
  ``canonicalize``; the hash check covers a symlinked directory pointing
  to the same content). Older ``reject_move`` batches whose photos were
  deleted just shrink; undoing an emptied latest batch exposes the
  previous batch, which only moves photos back. Import jobs of deleted
  photos lose their ``photo_id``, so their originals are no longer offered
  for deletion. A photo un-rejected after its check and before its files
  go is still deleted (a window of milliseconds inside a confirmed run).
  The XMP writer is not behind the shared lock, so it may rewrite the
  sidecar of a reject between the deletion of its file and of its catalog
  row, leaving an orphan ``.xmp``; no photo is at risk. A move of rejects
  that starts just after a run was accepted ends the run as cancelled.

Alternatives Considered
-----------------------

Move to the OS trash
~~~~~~~~~~~~~~~~~~~~

Rejected: not reliable on every setup, and space is not freed.

A new job stage
~~~~~~~~~~~~~~~

Rejected: ``Duplicate`` with a NULL ``photo_id`` and a message fits the
existing pipeline.

A synchronous command
~~~~~~~~~~~~~~~~~~~~~

Rejected: deleting many files must be a cancellable background run (hard
rule 7).

Tombstones before deleting files
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

Rejected: a failure would remember files that still exist. Tombstones and
the photo row change in one transaction after the files are gone.

Forgetting hashes entirely
~~~~~~~~~~~~~~~~~~~~~~~~~~

Rejected: importing the card again would bring the rejects back.

Decision Criteria
-----------------

Data safety, then not re-importing what the user threw away.

Rationale
---------

Checking each photo against the catalog right before deleting, and
refusing the whole run when the library cannot be read, keeps a wrong or
stale plan from deleting wanted files. Tombstones keep the delete from
being undone by the next import.

Consequences
------------

Positive
~~~~~~~~

- Rejects can be removed in the app, with space freed, and stay removed.

Negative
~~~~~~~~

- More code that deletes photos; no undo.
- ADR-0008's duplicate detection now also consults tombstones.
- Deleting a photo loses its import job's link, so its originals are no
  longer offered for deletion.

Risks
-----

- A user may confirm without reading; the dialog says deletion is
  permanent.
- A symlinked directory could point outside the library; the hash check
  limits this to files whose content matches the catalog.

Validation
----------

Tests in ``crates/app/src/reject_delete/``, ``crates/infra/tests/reject_delete.rs``
and ``ui/e2e/zz-rejects-delete.spec.ts`` cover the refused cases, changed
files, missing files, cancel and resume, tombstone duplicate detection,
Forget, and originals of tombstoned jobs never being deleted.

References
----------

- :doc:`ADR-0008 <0008-non-destructive-verified-import>`
- :doc:`ADR-0014 <0014-optional-source-deletion>`
- :doc:`ADR-0017 <0017-delete-originals-after-import>`
- :issue:`272`
