import { t } from "../i18n";

/** "about 40 min", "about 5 h" or "about 4 days" for a time left. */
export function formatTimeLeft(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (seconds < 2 * 3600) return t("duration.minutes", { count: minutes });
  if (seconds < 3 * 86400)
    return t("duration.hours", { count: Math.round(seconds / 3600) });
  return t("duration.days", { count: Math.round(seconds / 86400) });
}
