import { describe, expect, it } from "vitest";
import { openSuggestedRejects } from "./suggestions";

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
