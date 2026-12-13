import { SvelteSet } from "svelte/reactivity";

/** Each photo id's position in the list. */
function positions(list: readonly { id: number }[]): Record<number, number> {
  return Object.fromEntries(list.map((p, i) => [p.id, i]));
}

/**
 * Where the photo at `index` of `before` sits in `after`. A photo that left
 * the list (a decided photo under a decision filter) hands its place to the
 * next photo that stayed, else to the previous one; `null` when none did.
 */
export function remapIndex(
  before: readonly { id: number }[],
  after: readonly { id: number }[],
  index: number,
): number | null {
  const where = positions(after);
  for (let i = index; i < before.length; i++) {
    const at = where[before[i]!.id];
    if (at !== undefined) return at;
  }
  for (let i = Math.min(index, before.length) - 1; i >= 0; i--) {
    const at = where[before[i]!.id];
    if (at !== undefined) return at;
  }
  return null;
}

/**
 * Which photos are selected, by position in the timeline list. Click selects
 * one, Shift extends a range from the anchor, Ctrl/Cmd toggles.
 */
export class Selection {
  /** Selected list indices. */
  readonly selected = new SvelteSet<number>();
  /** The photo keyboard actions apply to (and ranges extend from). */
  focus = $state<number | null>(null);
  private anchor: number | null = null;

  has(index: number): boolean {
    return this.selected.has(index);
  }

  get size(): number {
    return this.selected.size;
  }

  click(index: number, mods: { shift?: boolean; toggle?: boolean } = {}): void {
    if (mods.shift && this.anchor !== null) {
      const [a, b] =
        this.anchor < index ? [this.anchor, index] : [index, this.anchor];
      if (!mods.toggle) this.selected.clear();
      for (let i = a; i <= b; i++) this.selected.add(i);
    } else if (mods.toggle) {
      if (this.selected.has(index)) this.selected.delete(index);
      else this.selected.add(index);
      this.anchor = index;
    } else {
      this.selected.clear();
      this.selected.add(index);
      this.anchor = index;
    }
    this.focus = index;
  }

  /** Moves the focus (and a single selection) to `index`, within [0, count). */
  moveTo(index: number, count: number, extend = false): void {
    if (count === 0) return;
    const clamped = Math.max(0, Math.min(count - 1, index));
    this.click(clamped, { shift: extend });
  }

  /**
   * Follows the photos to their new places after the list changed:
   * selected photos that stayed stay selected, and the focus moves with
   * its photo (or to the one that took its place).
   */
  remap(
    before: readonly { id: number }[],
    after: readonly { id: number }[],
  ): void {
    const where = positions(after);
    const kept = [...this.selected]
      .map((i) => before[i] && where[before[i].id])
      .filter((i): i is number => i !== undefined);
    this.selected.clear();
    for (const i of kept) this.selected.add(i);
    const move = (i: number | null) =>
      i === null ? null : remapIndex(before, after, i);
    this.focus = move(this.focus);
    this.anchor = move(this.anchor);
    if (this.focus !== null && this.selected.size === 0)
      this.selected.add(this.focus);
  }

  clear(): void {
    this.selected.clear();
    this.focus = null;
    this.anchor = null;
  }
}
