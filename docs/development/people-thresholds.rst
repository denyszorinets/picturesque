Evaluating People Thresholds
============================

People are grouped at fixed similarity thresholds (``PERSON_JOIN`` 0.45
for good views of a face, ``PERSON_ATTACH`` 0.55 for the others;
:doc:`/architecture/decisions/0021-library-wide-people`). They were chosen
without a real library. :repo:`crates/infra/examples/eval_people.rs`
measures them on your own catalog, using the people you named and merged
as ground truth (:doc:`/architecture/decisions/0022-naming-and-merging-people`).

.. code-block:: bash

   cargo run --release -p picturesque-infra --example eval_people -- \
       ~/.local/share/io.github.denyszorinets.picturesque/catalog.sqlite

The example copies the catalog (and its write-ahead log) to a temporary
folder and opens only the copy, so your catalog is never changed, even
when the copy needs a newer schema. It makes no network calls and prints
only totals: no names and no photos.

For each pair of thresholds (join 0.35–0.55, attach 0.45–0.65, in steps of
0.05) it groups the whole library from scratch, as the app does after a new
grouping version but without pins, and prints:

``split``
   The share of pairs of pinned faces of the same person that ended up in
   different people, or out of every person. Too high: one person is split
   in two.
``joined``
   The share of pairs of pinned faces of people with *different names*
   that ended up in the same person. Too high: different people are mixed.
``people``
   How many people the app would list (in at least two photos).

The current thresholds are marked ``*``. Pinned faces are the seed faces of
the people you named or merged, so the measure gets better the more people
you name and the more split people you merge. Thresholds that lower
``split`` without raising ``joined`` are candidates for a new
``PEOPLE_REVISION``; names and merges survive that regroup.
