import { t } from "../i18n";
import type { PhotoPage, PhotoQuery, PhotoSummary } from "../api";

/** The photos whose suggested reject is still open: suggested and not
 * yet picked or rejected. */
export function openSuggestedRejects<
  T extends Pick<PhotoSummary, "suggested_reject" | "flag">,
>(photos: T[]): T[] {
  return photos.filter(
    (p) => p.suggested_reject !== null && p.flag === "unflagged",
  );
}

/** `ids` in pieces of at most `size`, for queries that take a bounded
 * list of photo ids. */
export function chunks<T>(ids: T[], size: number): T[][] {
  const out: T[][] = [];
  for (let i = 0; i < ids.length; i += size) out.push(ids.slice(i, i + size));
  return out;
}

/** What the A key did, so a bulk reject is never silent. */
export function rejectedNote(count: number): string {
  if (count === 0) return t("suggest.none");
  return t("suggest.rejected", { count });
}

/** Every photo matching `query`, page by page (auto-picks to accept). */
export async function allPhotos(
  api: { queryPhotos(query: PhotoQuery): Promise<PhotoPage> },
  query: PhotoQuery,
  pageSize = 1000,
): Promise<PhotoSummary[]> {
  const photos: PhotoSummary[] = [];
  let cursor: string | null = null;
  do {
    const page: PhotoPage = await api.queryPhotos({
      ...query,
      limit: pageSize,
      cursor: cursor ?? undefined,
    });
    photos.push(...page.photos);
    cursor = page.next_cursor;
  } while (cursor !== null);
  return photos;
}
