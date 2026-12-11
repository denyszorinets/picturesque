import type { PhotoSummary } from "../api";

/** The photos whose suggested reject is still open: suggested and not
 * yet picked or rejected. */
export function openSuggestedRejects<
  T extends Pick<PhotoSummary, "suggested_reject" | "flag">,
>(photos: T[]): T[] {
  return photos.filter(
    (p) => p.suggested_reject !== null && p.flag === "unflagged",
  );
}
