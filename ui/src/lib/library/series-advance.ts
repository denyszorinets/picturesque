import type { PhotoSummary, SeriesView } from "../api";

/** What the advance order reads from the backend. */
export interface AdvanceApi {
  photoSeries(photoId: number): Promise<SeriesView>;
}

const undecided = (p: PhotoSummary | undefined) => p?.flag === "unflagged";

/**
 * Where to go after deciding the photo at `index`, working one series at a
 * time: the series' remaining undecided photos best first, and only then
 * the next series (entered at its best undecided photo) or single photo.
 *
 * `photos` is the loaded list in timeline order; `null` means there is
 * nowhere to go. Falls back to the plain next photo when a series is not
 * fully loaded (a stacked series, a far page).
 */
export async function nextToReview(
  photos: readonly (PhotoSummary | undefined)[],
  index: number,
  api: AdvanceApi,
): Promise<number | null> {
  const total = photos.length;
  const plain = index + 1 < total ? index + 1 : null;
  const here = photos[index];
  if (!here) return plain;
  const indexOf = (id: number) => photos.findIndex((p) => p?.id === id);

  let leave = index;
  if (here.series_id !== null && here.series_size > 1) {
    const series = await api.photoSeries(here.id);
    const ranking = series.ranking.map((r) => r.photo_id);
    const at = ranking.indexOf(here.id);
    if (at >= 0) {
      // After the current photo in ranking order, then back to the top.
      for (const id of [...ranking.slice(at + 1), ...ranking.slice(0, at)]) {
        const i = indexOf(id);
        if (i >= 0 && undecided(photos[i])) return i;
      }
      leave = Math.max(index, ...ranking.map(indexOf));
    }
  }

  const next = leave + 1;
  if (next >= total) return null;
  const target = photos[next];
  if (!target || target.series_id === null || target.series_size < 2)
    return next;
  const series = await api.photoSeries(target.id);
  for (const r of series.ranking) {
    const i = indexOf(r.photo_id);
    if (i >= 0 && undecided(photos[i])) return i;
  }
  const best = indexOf(series.ranking[0]?.photo_id ?? -1);
  return best >= 0 ? best : next;
}
