import type { AnalysisStatus, PipelineStatus } from "../api";
import { t } from "../i18n";

/** What the header's progress ring shows. */
export interface Ring {
  /** Short text next to the ring. */
  label: string;
  tone: "busy" | "paused" | "done";
  /** How full the ring is, 0–1, or `null` while the amount is unknown. */
  progress: number | null;
  /** Photos that failed to import, shown as a red count. */
  failed: number;
  /** One line per kind of work, for the details popover. */
  details: string[];
}

const photos = (count: number) => t("count.photos", { count });

function importLine(p: PipelineStatus | null): string | null {
  if (!p) return null;
  if (p.paused && p.queued > 0)
    return t("ring.importPausedLine", {
      reason: p.paused,
      photos: photos(p.queued),
    });
  if (p.queued > 0) {
    if (!p.active) return t("ring.importingLine", { count: p.queued });
    return t(
      p.active.stage === "reading"
        ? "ring.importingReading"
        : "ring.importingCopying",
      { count: p.queued, file: p.active.file_name },
    );
  }
  if (p.scanning) return t("ring.lookingLine");
  return t("ring.importDoneLine", { photos: photos(p.imported) });
}

function analysisLine(a: AnalysisStatus | null): string | null {
  if (!a) return null;
  const remaining = a.total - a.analyzed;
  if (a.paused && remaining > 0)
    return t("ring.analysisPausedLine", {
      reason: a.paused.split(";")[0]!,
      done: a.analyzed,
      total: a.total,
    });
  if (remaining > 0)
    return t("ring.analyzingLine", { done: a.analyzed, total: a.total });
  return t("ring.analysisDoneLine", { photos: photos(a.total) });
}

/**
 * Combines import and analysis progress into one ring: importing first,
 * then analysis, then done. `null` until either status is known.
 */
export function ringState(
  pipeline: PipelineStatus | null,
  analysis: AnalysisStatus | null,
): Ring | null {
  if (!pipeline && !analysis) return null;
  const failed = pipeline?.failed ?? 0;
  const details = [importLine(pipeline), analysisLine(analysis)].filter(
    (line): line is string => line !== null,
  );
  if (failed > 0)
    details.push(t("ring.failedLine", { photos: photos(failed) }));
  const ring = (
    tone: Ring["tone"],
    label: string,
    progress: number | null,
  ) => ({
    label,
    tone,
    progress,
    failed,
    details,
  });

  if (pipeline && pipeline.queued > 0) {
    return pipeline.paused
      ? ring("paused", t("ring.importPaused"), null)
      : ring("busy", t("ring.importing", { count: pipeline.queued }), null);
  }
  if (pipeline?.scanning) return ring("busy", t("ring.looking"), null);
  if (analysis && analysis.analyzed < analysis.total) {
    const progress = analysis.analyzed / analysis.total;
    return analysis.paused
      ? ring("paused", t("ring.analysisPaused"), progress)
      : ring(
          "busy",
          t("ring.analyzing", {
            done: analysis.analyzed,
            total: analysis.total,
          }),
          progress,
        );
  }
  return ring("done", t("ring.upToDate"), 1);
}
