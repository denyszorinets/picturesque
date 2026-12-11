import { describe, expect, it, vi } from "vitest";
import type { PhotoSummary, SeriesView } from "../api";
import {
  AUTO_ADVANCE_KEY,
  LibraryCursor,
  type CursorList,
} from "./library-cursor.svelte";
import type { Layout } from "./layout";
import { Selection } from "./selection.svelte";

function photo(id: number, series: number | null = null): PhotoSummary {
  return {
    id,
    flag: "unflagged",
    series_id: series,
    series_size: series === null ? 0 : 2,
  } as PhotoSummary;
}

function list(ids: number[]): CursorList & { photos: PhotoSummary[] } {
  const photos = ids.map((id) => photo(id));
  return {
    photos,
    get total() {
      return this.photos.length;
    },
    ensureLoaded: vi.fn(async () => {}),
  };
}

/** No series: the next photo is simply the next one. */
const api = {
  photoSeries: async () => ({ ranking: [] }) as unknown as SeriesView,
};

function memoryStorage(): Storage {
  const data = new Map<string, string>();
  return {
    getItem: (k) => data.get(k) ?? null,
    setItem: (k, v) => void data.set(k, v),
  } as Storage;
}

function setup(ids = [1, 2, 3, 4]) {
  const photos = list(ids);
  const selection = new Selection();
  const cursor = new LibraryCursor(photos, selection, api);
  return { photos, selection, cursor };
}

describe("LibraryCursor", () => {
  it.each<[string, (s: Selection, c: LibraryCursor) => void, number[]]>([
    ["nothing without a selection", () => {}, []],
    ["the focused photo", (s) => s.moveTo(2, 4), [2]],
    [
      "the selection",
      (s) => {
        s.click(0);
        s.click(2, { toggle: true });
      },
      [0, 2],
    ],
    [
      "the loupe photo over the selection",
      (s, c) => {
        s.click(0);
        c.loupe = 3;
      },
      [3],
    ],
  ])("targets %s", (_name, arrange, expected) => {
    const { selection, cursor } = setup();
    arrange(selection, cursor);
    expect(cursor.targets().sort()).toEqual(expected);
  });

  it("gives the first target's photo, once loaded", () => {
    const { photos, cursor } = setup();
    cursor.loupe = 1;
    expect(cursor.target()).toEqual({ index: 1, photo: photos.photos[1] });
    cursor.loupe = 9;
    expect(cursor.target()).toBeNull();
  });

  it("opens a photo in the loupe and selects it", () => {
    const { selection, cursor } = setup();
    cursor.open(2);
    expect(cursor.loupe).toBe(2);
    expect([...selection.selected]).toEqual([2]);
  });

  it.each<[string, string, boolean, number | null]>([
    ["starts at the first photo", "ArrowRight", false, 0],
    ["goes home", "Home", false, 0],
    ["goes to the end", "End", false, 3],
  ])("%s", (_name, key, extend, focus) => {
    const { selection, cursor } = setup();
    expect(cursor.navigate(key, extend, undefined)).toBe(true);
    expect(selection.focus).toBe(focus);
  });

  it("follows the layout's rows with the arrows", () => {
    const { selection, cursor } = setup();
    const tiles = (start: number, end: number) =>
      ({ kind: "tiles", start, end, top: 0, height: 100 }) as Layout["rows"][0];
    const layout = { rows: [tiles(0, 2), tiles(2, 4)] } as Layout;
    selection.moveTo(1, 4);
    cursor.navigate("ArrowDown", false, layout);
    expect(selection.focus).toBe(3);
    cursor.navigate("ArrowUp", true, layout);
    expect(selection.focus).toBe(1);
    // Photos 1 to 3.
    expect(selection.size).toBe(3);
  });

  it("clears the selection with Escape and ignores other keys", () => {
    const { selection, cursor } = setup();
    selection.click(1);
    expect(cursor.navigate("q", false, undefined)).toBe(false);
    expect(cursor.navigate("Escape", false, undefined)).toBe(true);
    expect(selection.size).toBe(0);
  });

  it("does not navigate an empty timeline", () => {
    const { cursor } = setup([]);
    expect(cursor.navigate("ArrowRight", false, undefined)).toBe(false);
  });

  it("moves the single selected tile on after a decision", async () => {
    const { selection, cursor } = setup();
    selection.click(1);
    await cursor.advance();
    expect(selection.focus).toBe(2);
  });

  it("stays put after a decision on several selected tiles", async () => {
    const { selection, cursor } = setup();
    selection.click(1);
    selection.click(2, { toggle: true });
    await cursor.advance();
    expect(selection.focus).toBe(2);
    expect(selection.size).toBe(2);
  });

  it("opens the next photo in the loupe after a decision", async () => {
    const { selection, cursor } = setup();
    cursor.open(1);
    await cursor.advance();
    expect(cursor.loupe).toBe(2);
    expect(selection.focus).toBe(2);
  });

  it("follows the next photo by id when the list changed meanwhile", async () => {
    const { photos, cursor } = setup();
    cursor.open(1);
    const done = cursor.advance();
    // The decided photo (id 2) drops out of a filtered list.
    photos.photos = photos.photos.filter((p) => p.id !== 2);
    cursor.loupe = 1;
    await done;
    // Photo id 3 is now at index 1.
    expect(cursor.loupe).toBe(1);
  });

  it("keeps the loupe on its photo after a refresh, and closes it when it left", () => {
    const { cursor } = setup();
    const before = [1, 2, 3].map((id) => photo(id));
    cursor.loupe = 2;
    cursor.remap(before, [photo(3), photo(1), photo(2)]);
    expect(cursor.loupe).toBe(0);
    cursor.remap([photo(3)], []);
    expect(cursor.loupe).toBeNull();
  });

  it("keeps the auto-advance choice", () => {
    const storage = memoryStorage();
    const first = new LibraryCursor(list([1]), new Selection(), api, storage);
    expect(first.autoAdvance).toBe(false);
    first.autoAdvance = true;
    expect(storage.getItem(AUTO_ADVANCE_KEY)).toBe("true");

    const again = new LibraryCursor(list([1]), new Selection(), api, storage);
    expect(again.autoAdvance).toBe(true);
  });
});
