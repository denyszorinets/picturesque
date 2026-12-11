import { describe, expect, it } from "vitest";
import { chunks, openSuggestedRejects, rejectedNote } from "./suggestions";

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
