import { describe, expect, it } from "vitest";
import { Selection, remapIndex } from "./selection.svelte";

const list = (s: Selection) => [...s.selected].sort((a, b) => a - b);

describe("Selection", () => {
  it("selects one photo on a plain click", () => {
    const s = new Selection();
    s.click(3);
    s.click(5);

    expect(list(s)).toEqual([5]);
    expect(s.focus).toBe(5);
  });

  it("extends a range from the anchor with shift", () => {
    const s = new Selection();
    s.click(4);
    s.click(7, { shift: true });
    expect(list(s)).toEqual([4, 5, 6, 7]);

    s.click(2, { shift: true });
    expect(list(s)).toEqual([2, 3, 4]);
  });

  it("toggles with ctrl/cmd and adds ranges to the selection", () => {
    const s = new Selection();
    s.click(1);
    s.click(3, { toggle: true });
    s.click(1, { toggle: true });
    expect(list(s)).toEqual([3]);

    // The last ctrl/cmd-clicked photo is the anchor, as in file managers.
    s.click(5, { shift: true, toggle: true });
    expect(list(s)).toEqual([1, 2, 3, 4, 5]);
  });

  it("moves within bounds and can extend", () => {
    const s = new Selection();
    s.moveTo(-3, 10);
    expect(s.focus).toBe(0);
    s.moveTo(2, 10, true);
    expect(list(s)).toEqual([0, 1, 2]);
    s.moveTo(99, 10);
    expect(list(s)).toEqual([9]);
  });

  it("clears", () => {
    const s = new Selection();
    s.click(1);
    s.clear();

    expect(s.size).toBe(0);
    expect(s.focus).toBeNull();
  });
});

describe("remapping after the list changed", () => {
  const list = (...ids: number[]) => ids.map((id) => ({ id }));

  it("follows a photo to its new place", () => {
    expect(remapIndex(list(1, 2, 3, 4), list(2, 3, 4), 2)).toBe(1);
    expect(remapIndex(list(1, 2, 3, 4), list(4, 3, 2, 1), 0)).toBe(3);
  });

  it("hands a removed photo's place to the next one that stayed", () => {
    expect(remapIndex(list(1, 2, 3, 4), list(1, 3, 4), 1)).toBe(1);
    expect(remapIndex(list(1, 2, 3), list(1), 1)).toBe(0);
    expect(remapIndex(list(1, 2), list(7), 0)).toBeNull();
  });

  it("keeps the selection and focus on their photos", () => {
    const selection = new Selection();
    selection.click(1);
    selection.click(3, { toggle: true });
    selection.remap(list(1, 2, 3, 4, 5), list(2, 4, 5));
    // 2 stays (now 0); 4 stays (now 1); focus was 4.
    expect([...selection.selected].sort()).toEqual([0, 1]);
    expect(selection.focus).toBe(1);

    // The focused photo was decided and left: the next one is focused.
    const solo = new Selection();
    solo.click(1);
    solo.remap(list(1, 2, 3), list(1, 3));
    expect(solo.focus).toBe(1);
    expect([...solo.selected]).toEqual([1]);
  });
});
