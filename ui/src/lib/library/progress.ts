import type { PhotoFacets } from "../api";

/**
 * How far culling the photos in view has come, by series: `null` when no
 * series is in view.
 */
export function seriesProgress(
  facets: Pick<PhotoFacets, "series" | "series_undecided">,
): string | null {
  const { series, series_undecided: left } = facets;
  if (series === 0) return null;
  // "series" is the same in the singular and the plural.
  if (left === 0)
    return series === 1 ? "Series decided" : `All ${series} series decided`;
  return `${left} of ${series} series left`;
}
