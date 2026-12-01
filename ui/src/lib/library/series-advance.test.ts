import { describe, expect, it } from "vitest";
import type { PhotoSummary, SeriesView } from "../api";
import { nextToReview } from "./series-advance";

function photo(
  id: number,
  series: number | null,
  size: number,
  flag: PhotoSummary["flag"] = "unflagged",
): PhotoSummary {
  return {
    id,
    flag,
    series_id: series,
    series_size: size,
  } as PhotoSummary;
}

/** Series by first id, with members ranked as given. */
const rankings: Record<number, number[]> = { 1: [3, 1, 2], 4: [5, 4] };

const api = {
  async photoSeries(id: number): Promise<SeriesView> {
    const ranking = Object.values(rankings).find((r) => r.includes(id)) ?? [];
    return {
      ranking: ranking.map((photo_id) => ({ photo_id })),
    } as unknown as SeriesView;
  },
};

describe("nextToReview", () => {
  // Timeline: 1 2 3 (series 1), 4 5 (series 4), 6 single.
  const list = (flags: Record<number, PhotoSummary["flag"]> = {}) => [
    photo(1, 1, 3, flags[1]),
    photo(2, 1, 3, flags[2]),
    photo(3, 1, 3, flags[3]),
    photo(4, 4, 2, flags[4]),
    photo(5, 4, 2, flags[5]),
    photo(6, null, 0, flags[6]),
  ];

  it.each([
    // [current index, flags, expected index]
    [0, {}, 1], // photo 1 -> the one ranked after it: 2
    [2, {}, 0], // photo 3 is the best -> next ranked is 1
    [1, { 1: "pick" }, 2], // wraps past the decided photo 1 to 3
  ] as const)("series first: from %i", async (from, flags, expected) => {
    const flagged = flags as Record<number, PhotoSummary["flag"]>;
    expect(await nextToReview(list(flagged), from, api)).toBe(expected);
  });

  it("leaves a finished series for the best photo of the next", async () => {
    const flags = { 1: "pick", 2: "reject", 3: "pick" } as const;
    expect(await nextToReview(list(flags), 1, api)).toBe(4);
  });

  it("moves on to a single photo and stops at the end", async () => {
    const flags = { 4: "pick", 5: "reject" } as const;
    expect(await nextToReview(list(flags), 3, api)).toBe(5);
    expect(await nextToReview(list(), 5, api)).toBeNull();
  });
});
