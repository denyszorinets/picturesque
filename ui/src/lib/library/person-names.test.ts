import { beforeEach, describe, expect, it } from "vitest";
import {
  forgetNames,
  personLabel,
  personName,
  rememberNames,
  setName,
} from "./person-names.svelte";

describe("person names", () => {
  beforeEach(forgetNames);

  it("labels people by name, else by number", () => {
    rememberNames([
      { id: 1, name: "Ana" },
      { id: 2, name: null },
    ]);
    expect(personLabel(1)).toBe("Ana");
    expect(personLabel(2)).toBe("Person 2");
    expect(personLabel(3)).toBe("Person 3");
  });

  it("prefers what it saw over a fallback", () => {
    expect(personName(4, "Bo")).toBe("Bo");
    setName(4, "  Bob ");
    expect(personName(4, "Bo")).toBe("Bob");
    setName(4, " ");
    expect(personName(4, "Bo")).toBeNull();
    expect(personLabel(4, "Bo")).toBe("Person 4");
  });
});
