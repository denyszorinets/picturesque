import type { PhotoSummary, SubjectView } from "../api";

const BRANCH: Record<SubjectView, string> = {
  person: "People",
  animal: "Animals",
  other: "Scene",
};

/** What a series photo's tile says about where it sits in its series. */
export interface SeriesLabel {
  /** Branch and pose, like "People · Pose 1"; only on a leaf's first photo. */
  head: string | null;
  /** View angle (when the pose has several) and camera settings. */
  tag: string | null;
}

/**
 * The label of a photo in a series, or `null` for one in none. `first`
 * is whether it opens its leaf (subject, pose, view, camera settings) in
 * the timeline.
 */
export function seriesLabel(
  photo: PhotoSummary,
  first: boolean,
): SeriesLabel | null {
  if (photo.series_id === null || photo.series_size < 2 || !photo.subject)
    return null;
  const head = [
    BRANCH[photo.subject],
    photo.pose === null ? null : `Pose ${photo.pose}`,
  ]
    .filter(Boolean)
    .join(" · ");
  const tag = [
    photo.view !== null && photo.view > 1 ? `View ${photo.view}` : null,
    photo.settings_tag || null,
  ]
    .filter(Boolean)
    .join(" · ");
  return { head: first ? head : null, tag: tag || null };
}

/** Whether the photo at `index` opens a leaf in the loaded timeline. */
export function opensLeaf(photos: PhotoSummary[], index: number): boolean {
  const photo = photos[index];
  if (!photo || photo.leaf_id === null) return false;
  return photos[index - 1]?.leaf_id !== photo.leaf_id;
}
