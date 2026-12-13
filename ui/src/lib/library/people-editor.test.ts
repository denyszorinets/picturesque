import { beforeEach, describe, expect, it } from "vitest";
import type { PersonView } from "../api";
import { PeopleEditor, type PeopleCommands } from "./people-editor.svelte";
import { forgetNames, personName } from "./person-names.svelte";

const person = (id: number, name: string | null = null): PersonView => ({
  id,
  name,
  photos: 2,
  best_photo_id: id * 10,
  face: null,
});

function setup(fail = false) {
  const calls: string[] = [];
  let reloads = 0;
  const commands: PeopleCommands = {
    rename: async (id, name) => {
      if (fail) throw new Error("down");
      calls.push(`rename ${id} ${name}`);
    },
    merge: async (into, from) => {
      calls.push(`merge ${into} ${from.join(",")}`);
    },
    unmerge: async (id) => {
      calls.push(`unmerge ${id}`);
    },
  };
  const editor = new PeopleEditor(commands, async () => {
    reloads += 1;
  });
  return { editor, calls, reloads: () => reloads };
}

describe("PeopleEditor", () => {
  beforeEach(forgetNames);

  it("renames and remembers the name", async () => {
    const { editor, calls, reloads } = setup();
    await editor.rename(3, "  Ana ");
    await editor.rename(3, "Ana");
    await editor.rename(3, " ");
    expect(calls).toEqual(["rename 3 Ana", "rename 3 null"]);
    expect(personName(3, "x")).toBeNull();
    expect(reloads()).toBe(2);
  });

  it("shows why a rename failed", async () => {
    const { editor } = setup(true);
    await editor.rename(3, "Ana");
    expect(editor.error).toBe("down");
    expect(editor.busy).toBe(false);
  });

  it("merges the picked people and undoes it", async () => {
    const { editor, calls } = setup();
    const people = [person(1), person(2), person(3)];
    expect(await editor.merge(1, people)).toBe(false);
    editor.startMerge();
    editor.toggle(2);
    editor.toggle(3);
    editor.toggle(3);
    editor.toggle(3);
    expect(editor.merging).toEqual([2, 3]);
    expect(await editor.merge(1, people)).toBe(true);
    expect(editor.merging).toBeNull();
    expect(editor.last).toEqual({ into: 1, from: [2, 3] });
    expect(await editor.undo()).toBe(true);
    expect(calls).toEqual(["merge 1 2,3", "unmerge 2", "unmerge 3"]);
    expect(editor.last).toBeNull();
  });

  it("asks again when several of the people have names", async () => {
    const { editor, calls } = setup();
    const people = [person(1, "Ana"), person(2, "Anna"), person(3)];
    editor.startMerge();
    editor.toggle(3);
    expect(editor.namesClash(1, people)).toBe(false);
    editor.toggle(2);
    expect(editor.namesClash(1, people)).toBe(true);
    expect(await editor.merge(1, people)).toBe(false);
    expect(editor.confirming).toBe(true);
    expect(calls).toEqual([]);
    expect(await editor.merge(1, people)).toBe(true);
    expect(calls).toEqual(["merge 1 3,2"]);
  });

  it("forgets a pending merge when cancelled", () => {
    const { editor } = setup();
    editor.startMerge();
    editor.toggle(2);
    editor.cancelMerge();
    editor.toggle(3);
    expect(editor.merging).toBeNull();
  });
});
