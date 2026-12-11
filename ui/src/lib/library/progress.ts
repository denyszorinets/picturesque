import { t } from "../i18n";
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
  if (left === 0)
    return series === 1
      ? t("progress.decidedOne")
      : t("progress.decidedAll", { count: series });
  return t("progress.left", { left, total: series });
}
