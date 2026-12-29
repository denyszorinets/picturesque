import { t } from "../i18n";
import {
  ApiError,
  type PhotoPage,
  type PhotoQuery,
  type PhotoSummary,
  type SeriesEditView,
  type SeriesLevelView,
  type SeriesView,
} from "../api";
import type { Decided } from "./culling.svelte";
import type { LibraryCursor } from "./library-cursor.svelte";
import type { Selection } from "./selection.svelte";
import { chunks, openSuggestedRejects, rejectedNote } from "./suggestions";

/** Backend calls the series keys need (injectable for tests). */
export interface SeriesApi {
  photoSeries(photoId: number): Promise<SeriesView>;
  editSeries(
    photoId: number,
    edit: SeriesEditView | null,
    level: SeriesLevelView,
  ): Promise<SeriesView>;
  chooseBest(photoId: number, best: boolean): Promise<SeriesView>;
  queryPhotos(query: PhotoQuery): Promise<PhotoPage>;
}

/** The timeline as the series keys use it (the library store). */
export interface SeriesList {
  readonly photos: PhotoSummary[];
  readonly total: number;
  refresh(): Promise<void>;
}

/** Rejects photos as one undoable step (the culling history). */
export interface Rejecter {
  flagPhotos(photos: Decided[], flag: "reject"): Promise<void>;
}

/** A comparison to show: photo ids, the active one, series scores. */
export interface CompareRequest {
  ids: number[];
  activeId?: number;
  scores?: Record<number, number | null>;
}

/** The most photo ids one `query_photos` call takes. */
const QUERY_IDS = 1000;

/**
 * The series keys: compare (`c`), best (`b`), accept suggested rejects
 * (`a`), and split or join a series or pose (`s`, `j`). Each clears the
 * last error and note; the open comparison lives here too.
 */
export class SeriesActions {
  error = $state<string | null>(null);
  /** What the last `a` did; cleared by the next series action. */
  note = $state<string | null>(null);
  /** The open comparison. */
  compare = $state<CompareRequest | null>(null);

  constructor(
    private readonly api: SeriesApi,
    private readonly list: SeriesList,
    private readonly selection: Selection,
    private readonly cursor: LibraryCursor,
    private readonly culling: () => Rejecter,
  ) {}

  /** Runs `action` for the target photo of a series, reporting errors. */
  private async onSeries(
    action: (photo: PhotoSummary, index: number) => Promise<void>,
  ): Promise<void> {
    const target = this.cursor.target();
    if (!target || target.photo.series_id === null) return;
    this.error = null;
    this.note = null;
    try {
      await action(target.photo, target.index);
    } catch (e) {
      this.error = ApiError.from(e).message;
    }
  }

  /** `s` / `j`: splits the series before the target photo, or joins it to
   * the photo taken before it; again removes the correction. Shift works
   * on the pose instead. */
  async correct(
    edit: SeriesEditView,
    level: SeriesLevelView = "group",
  ): Promise<void> {
    const target = this.cursor.target();
    if (!target) return;
    const { photo, index } = target;
    this.error = null;
    this.note = null;
    // Poses exist for people and animals only.
    if (level === "pose" && (photo.series_id === null || photo.pose === null)) {
      this.error = t("library.posesOnly");
      return;
    }
    try {
      const current = await this.api.photoSeries(photo.id);
      const set = level === "pose" ? current.pose_edit : current.edit;
      await this.api.editSeries(photo.id, set === edit ? null : edit, level);
      await this.list.refresh();
      // A correction reorders the timeline: keep the focus on the photo.
      const at = this.list.photos.findIndex((p) => p?.id === photo.id);
      if (at >= 0 && at !== index && this.selection.focus === index)
        this.selection.moveTo(at, this.list.total);
    } catch (e) {
      this.error = ApiError.from(e).message;
    }
  }

  /** `c`: compares the selected photos, or else the series of the target
   * photo (best first). */
  async openCompare(): Promise<void> {
    this.error = null;
    this.note = null;
    const { loupe } = this.cursor;
    const photos = this.list.photos;
    const focus = this.selection.focus;
    const focusId =
      (loupe !== null ? photos[loupe]?.id : undefined) ??
      (focus !== null ? photos[focus]?.id : undefined);
    if (loupe === null && this.selection.size >= 2) {
      const ids = [...this.selection.selected]
        .sort((a, b) => a - b)
        .map((i) => photos[i]?.id)
        .filter((id): id is number => id !== undefined);
      this.compare = { ids, activeId: focusId };
      return;
    }
    const photo = this.cursor.target()?.photo;
    if (!photo || photo.series_id === null) {
      this.error = t("library.compareNeeds");
      return;
    }
    try {
      const series = await this.api.photoSeries(photo.id);
      // A view can have just one shot even when its time group has several.
      // Scores are only comparable within the same view.
      if (series.ranking.length < 2) {
        if (series.photo_ids.length < 2) {
          this.error = t("library.compareNeeds");
          return;
        }
        this.compare = { ids: series.photo_ids, activeId: photo.id };
        this.cursor.loupe = null;
        return;
      }
      this.compare = {
        ids: series.ranking.map((r) => r.photo_id),
        activeId: photo.id,
        scores: Object.fromEntries(
          series.ranking.map((r) => [r.photo_id, r.score]),
        ),
      };
      this.cursor.loupe = null;
    } catch (e) {
      this.error = ApiError.from(e).message;
    }
  }

  /** Closes the comparison and selects the photo it ended on. */
  closeCompare(activeId: number | undefined): void {
    this.compare = null;
    const index = this.list.photos.findIndex((p) => p.id === activeId);
    if (index >= 0) this.selection.click(index);
  }

  /** `a`: rejects the open suggested rejects of the target photo's
   * series, as one undoable step. */
  acceptSuggestedRejects(): Promise<void> {
    return this.onSeries(async (photo) => {
      const series = await this.api.photoSeries(photo.id);
      const rejects = [];
      for (const ids of chunks(series.photo_ids, QUERY_IDS)) {
        const page = await this.api.queryPhotos({
          photo_ids: ids,
          limit: ids.length,
        });
        rejects.push(...openSuggestedRejects(page.photos));
      }
      if (rejects.length > 0)
        await this.culling().flagPhotos(rejects, "reject");
      this.note = rejectedNote(rejects.length);
    });
  }

  /** `b`: makes the target photo the best of its series, or withdraws
   * the choice when it already is. */
  chooseBest(): Promise<void> {
    return this.onSeries(async (photo) => {
      const series = await this.api.chooseBest(photo.id, !photo.best_in_series);
      // Recomputed synchronously: show it without waiting for the event.
      if (series.series_id !== null) await this.list.refresh();
    });
  }

  /** Runs the series key `key`; false when it is not one. */
  key(key: string, shift: boolean): boolean {
    const level: SeriesLevelView = shift ? "pose" : "group";
    const actions: Partial<Record<string, () => Promise<void>>> = {
      a: () => this.acceptSuggestedRejects(),
      b: () => this.chooseBest(),
      c: () => this.openCompare(),
      s: () => this.correct("split", level),
      j: () => this.correct("join", level),
    };
    const action = actions[key.toLowerCase()];
    if (!action) return false;
    void action();
    return true;
  }
}
