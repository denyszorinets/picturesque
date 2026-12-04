import { describe, expect, it } from "vitest";
import type { PhotoSummary } from "../api";
import { opensLeaf, seriesLabel } from "./series-label";

function photo(over: Partial<PhotoSummary>): PhotoSummary {
  return {
    id: 1,
    series_id: 1,
    series_size: 4,
    leaf_id: 1,
    subject: "person",
    pose: 1,
    view: 1,
    settings_tag: "45mm f/4 1/250",
    ...over,
  } as PhotoSummary;
}

describe("seriesLabel", () => {
  it("names the branch and pose on a leaf's first photo only", () => {
    expect(seriesLabel(photo({}), true)).toEqual({
      head: "People · Pose 1",
      tag: "45mm f/4 1/250",
    });
    expect(seriesLabel(photo({}), false)).toEqual({
      head: null,
      tag: "45mm f/4 1/250",
    });
  });

  it("has no pose for scenes and shows the view when there are several", () => {
    expect(
      seriesLabel(photo({ subject: "other", pose: null, view: 2 }), true),
    ).toEqual({ head: "Scene", tag: "View 2 · 45mm f/4 1/250" });
    expect(seriesLabel(photo({ subject: "animal", pose: 2 }), true)?.head).toBe(
      "Animals · Pose 2",
    );
  });

  it("is empty outside series and without a tag", () => {
    expect(seriesLabel(photo({ series_id: null }), true)).toBeNull();
    expect(seriesLabel(photo({ series_size: 1 }), true)).toBeNull();
    expect(seriesLabel(photo({ settings_tag: "" }), false)?.tag).toBeNull();
  });
});

describe("opensLeaf", () => {
  it("is true where the leaf changes", () => {
    const list = [
      photo({ leaf_id: 1 }),
      photo({ leaf_id: 1 }),
      photo({ leaf_id: 2 }),
    ];
    expect([0, 1, 2].map((i) => opensLeaf(list, i))).toEqual([
      true,
      false,
      true,
    ]);
    expect(opensLeaf([photo({ leaf_id: null })], 0)).toBe(false);
  });
});
