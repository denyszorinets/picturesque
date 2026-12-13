import { t, type MessageKey } from "../i18n";
import type { PhotoSummary, SubjectView } from "../api";

const BRANCH = {
  person: "series.person",
  animal: "series.animal",
  other: "series.other",
} as const satisfies Record<SubjectView, MessageKey>;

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
    t(BRANCH[photo.subject]),
    photo.pose === null ? null : t("series.pose", { pose: photo.pose }),
  ]
    .filter(Boolean)
    .join(" · ");
  const tag = [
    photo.view !== null && photo.view > 1
      ? t("series.view", { view: photo.view })
      : null,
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

/** Number of sub-series colors (`--leaf-0` … `--leaf-5` in app.css). */
export const LEAF_COLORS = 6;

/**
 * The color slot of a photo's sub-series. People and animals take it from
 * the pose, so the same pose looks the same across views and settings;
 * scenes take it from the camera settings.
 */
export function leafColor(photo: PhotoSummary): number {
  if (photo.pose !== null) return (photo.pose - 1) % LEAF_COLORS;
  let h = photo.view ?? 0;
  for (const c of photo.settings_tag ?? "") h = (h * 31 + c.charCodeAt(0)) | 0;
  return Math.abs(h) % LEAF_COLORS;
}
