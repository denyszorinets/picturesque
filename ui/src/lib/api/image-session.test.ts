import { describe, expect, it } from "vitest";
import { imageUrl, startImageSession } from ".";

describe("image sessions", () => {
  it("make every image URL new when another folder is opened", () => {
    const first = imageUrl(12, "grid");
    expect(first).not.toContain("?");
    startImageSession();
    const second = imageUrl(12, "grid");
    expect(second).toBe(`${first}?s=1`);
    startImageSession();
    expect(imageUrl(12, "grid")).toBe(`${first}?s=2`);
  });
});
