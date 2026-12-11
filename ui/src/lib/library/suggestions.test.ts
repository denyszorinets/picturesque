import { describe, expect, it, vi } from "vitest";
import type { PhotoPage, PhotoQuery, PhotoSummary } from "../api";
import {
  allPhotos,
  chunks,
  openSuggestedRejects,
  rejectedNote,
} from "./suggestions";

describe("openSuggestedRejects", () => {
  it("keeps undecided photos with a suggestion", () => {
    const photos = [
      { id: 1, suggested_reject: "blurred", flag: "unflagged" },
      { id: 2, suggested_reject: null, flag: "unflagged" },
      { id: 3, suggested_reject: "duplicate", flag: "pick" },
      { id: 4, suggested_reject: "duplicate", flag: "unflagged" },
      { id: 5, suggested_reject: "blurred", flag: "reject" },
    ] as const;
    expect(openSuggestedRejects([...photos]).map((p) => p.id)).toEqual([1, 4]);
  });
});

describe("chunks", () => {
  it.each([
    [[], 2, []],
    [[1, 2, 3], 2, [[1, 2], [3]]],
    [[1, 2], 2, [[1, 2]]],
  ])("%j by %i", (ids, size, expected) => {
    expect(chunks(ids, size)).toEqual(expected);
  });
});

describe("rejectedNote", () => {
  it.each([
    [0, "No suggested rejects in this series"],
    [1, "Rejected 1 suggested photo (Ctrl+Z to undo)"],
    [3, "Rejected 3 suggested photos (Ctrl+Z to undo)"],
  ])("%i", (count, text) => {
    expect(rejectedNote(count)).toBe(text);
  });
});

describe("allPhotos", () => {
  it("follows the pages to the end", async () => {
    const pages: Record<string, PhotoPage> = {
      start: {
        photos: [{ id: 1 }, { id: 2 }],
        next_cursor: "b",
      } as unknown as PhotoPage,
      b: { photos: [{ id: 3 }], next_cursor: null } as unknown as PhotoPage,
    };
    const queryPhotos = vi.fn(
      async (q: PhotoQuery) => pages[q.cursor ?? "start"]!,
    );

    const photos = await allPhotos({ queryPhotos }, { auto_picked: true }, 2);

    expect(photos.map((p: PhotoSummary) => p.id)).toEqual([1, 2, 3]);
    expect(queryPhotos).toHaveBeenNthCalledWith(1, {
      auto_picked: true,
      limit: 2,
      cursor: undefined,
    });
    expect(queryPhotos).toHaveBeenNthCalledWith(2, {
      auto_picked: true,
      limit: 2,
      cursor: "b",
    });
  });
});
