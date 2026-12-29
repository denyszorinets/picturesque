import { t } from "../i18n";

/** Translate known pipeline messages, leaving filenames and diagnostics intact. */
function detailText(text: string, file: boolean): string {
  if (file) {
    if (text === "catalogued in place") return t("log.inPlace");
    const imported = /^imported to (.+)$/.exec(text);
    if (imported) return t("log.imported", { path: imported[1]! });
    const duplicate = /^skipped, (.+) is already in the library$/.exec(text);
    if (duplicate) return t("log.duplicate", { file: duplicate[1]! });
  } else {
    const folder = /^(Added|Removed) import folder (.+)$/.exec(text);
    if (folder)
      return t(folder[1] === "Added" ? "log.added" : "log.removed", {
        path: folder[2]!,
      });
    const scan = /^Found (\d+) new photos in (.+)$/.exec(text);
    if (scan) return t("log.found", { total: scan[1]!, path: scan[2]! });
  }
  return text;
}

/** A log message split for display: what it is about, and what happened. */
export interface LogLine {
  /** The file (or thing) the message is about, or `null` if it names none. */
  subject: string | null;
  /** The rest of the message, in pieces that may wrap after each `/`. */
  detail: string[];
}

/**
 * Splits `IMG_0042.JPG: imported to 2026/2026-10-12/IMG_0042.JPG` into its
 * subject and detail. Paths in the detail break after a `/`, never inside a
 * name such as `2026-10-12`.
 */
export function logLine(message: string): LogLine {
  const at = message.indexOf(": ");
  const subject = at > 0 ? message.slice(0, at) : null;
  const rest = at > 0 ? message.slice(at + 2) : message;
  return {
    subject,
    detail: detailText(rest, subject !== null).split(/(?<=[/\\])/),
  };
}
