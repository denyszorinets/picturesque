import type { PhotoSummary } from "../api";
import { neighbour, type Direction, type Layout } from "./layout";
import { nextToReview, type AdvanceApi } from "./series-advance";
import { remapIndex, type Selection } from "./selection.svelte";

/** The timeline as the cursor reads it (the library store). */
export interface CursorList {
  readonly photos: PhotoSummary[];
  readonly total: number;
  ensureLoaded(index: number): Promise<void>;
}

/** Where the auto-advance choice is kept between runs. */
export const AUTO_ADVANCE_KEY = "picturesque.autoAdvance";

const ARROWS: Partial<Record<string, Direction>> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowUp: "up",
  ArrowDown: "down",
};

/**
 * Where the library's keys act: the photo open in the loupe, else the
 * selection. Moves through the grid with the arrow keys and on to the
 * next photo after a decision.
 */
export class LibraryCursor {
  /** Index of the photo open in the loupe. */
  loupe = $state<number | null>(null);
  private advanceAfterDecision = $state(false);

  constructor(
    private readonly list: CursorList,
    private readonly selection: Selection,
    private readonly api: AdvanceApi,
    private readonly storage: Storage | null = null,
  ) {
    try {
      this.advanceAfterDecision = storage?.getItem(AUTO_ADVANCE_KEY) === "true";
    } catch {
      // A convenience only.
    }
  }

  /** In the loupe, move to the next photo after every decision; kept. */
  get autoAdvance(): boolean {
    return this.advanceAfterDecision;
  }

  set autoAdvance(on: boolean) {
    this.advanceAfterDecision = on;
    try {
      this.storage?.setItem(AUTO_ADVANCE_KEY, String(on));
    } catch {
      // A convenience only.
    }
  }

  /** The photos a key applies to: the loupe photo, else the selection,
   * else the focused photo. */
  targets(): number[] {
    if (this.loupe !== null) return [this.loupe];
    if (this.selection.size > 0) return [...this.selection.selected];
    return this.selection.focus === null ? [] : [this.selection.focus];
  }

  /** The first target and its photo, when it is loaded. */
  target(): { index: number; photo: PhotoSummary } | null {
    const [index] = this.targets();
    const photo = index === undefined ? undefined : this.list.photos[index];
    return index === undefined || !photo ? null : { index, photo };
  }

  /** Opens the photo at `index` in the loupe. */
  open(index: number): void {
    this.selection.click(index);
    this.loupe = index;
  }

  /** A refresh replaced the list: the selection and the loupe follow
   * their photos; the loupe closes when its photo left. */
  remap(before: PhotoSummary[], after: PhotoSummary[]): void {
    this.selection.remap(before, after);
    if (this.loupe === null) return;
    const to = remapIndex(before, after, this.loupe);
    if (to !== this.loupe) this.loupe = to;
  }

  /** After a decision: the next photo to review in the loupe, or the next
   * tile when one photo is selected. */
  async advance(): Promise<void> {
    const total = this.list.total;
    if (this.loupe === null) {
      const focus = this.selection.focus;
      if (this.selection.size > 1 || focus === null) return;
      const to = Math.min(focus + 1, total - 1);
      void this.list.ensureLoaded(to);
      this.selection.moveTo(to, total);
      return;
    }
    const list = this.list.photos;
    const from = this.loupe;
    const fromId = list[from]?.id;
    // Series by series: a series' undecided photos best first, then on.
    const to = await nextToReview(list, from, this.api).catch(() =>
      from + 1 < total ? from + 1 : null,
    );
    // Photos are followed by id: a refresh meanwhile can drop the decided
    // photo and shift every position.
    const now = this.list.photos;
    if (to === null || this.loupe === null) return;
    // The user moved on by themselves.
    if (now[this.loupe]?.id !== fromId && now.some((p) => p.id === fromId))
      return;
    const target = list[to]?.id;
    const at = now.findIndex((p) => p.id === target);
    if (at < 0) return;
    this.loupe = at;
    this.selection.click(at);
    void this.list.ensureLoaded(at);
  }

  /** Moves through the grid with arrows, Home and End; Escape clears the
   * selection. Returns whether the key was used. */
  navigate(key: string, extend: boolean, layout: Layout | undefined): boolean {
    const total = this.list.total;
    if (total === 0) return false;
    const from = this.selection.focus ?? -1;
    const direction = ARROWS[key];
    let to: number | null = null;
    if (direction)
      to =
        from < 0
          ? 0
          : layout
            ? neighbour(layout.rows, from, direction, total)
            : from;
    else if (key === "Home") to = 0;
    else if (key === "End") to = total - 1;
    else if (key === "Escape") {
      this.selection.clear();
      return true;
    }
    if (to === null) return false;
    void this.list.ensureLoaded(to);
    this.selection.moveTo(to, total, extend);
    return true;
  }
}
