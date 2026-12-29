import { t } from "../i18n";
import { sourceMessages } from "../i18n/languages";

const features = [
  "analysis.scores",
  "analysis.faces",
  "analysis.pose",
] as const;

/**
 * Tells what is not analyzed until its AI model is downloaded
 * (`waiting_for_models` of the analysis status), or `null` when nothing
 * waits.
 */
export function waitingNote(waiting: readonly string[]): string | null {
  if (waiting.length === 0) return null;
  const models = waiting.map((feature) => {
    const key = features.find((k) => sourceMessages[k] === feature);
    return key ? t(key) : feature;
  });
  return t("analysis.waiting", {
    models: models.join(t("analysis.separator")),
  });
}
