import { describe, expect, it } from "vitest";
import { seriesProgress } from "./progress";

describe("seriesProgress", () => {
  it.each([
    [0, 0, null],
    [40, 12, "12 of 40 series left"],
    [40, 40, "40 of 40 series left"],
    [40, 0, "All 40 series decided"],
    [1, 1, "1 of 1 series left"],
    [1, 0, "Series decided"],
  ])("%i series, %i undecided: %s", (series, undecided, expected) => {
    expect(seriesProgress({ series, series_undecided: undecided })).toBe(
      expected,
    );
  });
});
