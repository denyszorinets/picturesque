import { describe, expect, it } from "vitest";
import { I18n } from "./i18n.svelte";
import { sourceMessages, type Language } from "./languages";

/** Test languages: "xx" translates the key, "yy" translates nothing. */
const languages: Record<string, Language> = {
  en: { name: "English", messages: sourceMessages },
  xx: { name: "Xx", messages: { "language.system": "System: {name}" } },
  yy: { name: "Yy", messages: {} },
};

function memoryStorage(initial: Record<string, string> = {}) {
  const items = new Map(Object.entries(initial));
  return {
    items,
    getItem: (k: string) => items.get(k) ?? null,
    setItem: (k: string, v: string) => void items.set(k, v),
    removeItem: (k: string) => void items.delete(k),
  };
}

describe("I18n", () => {
  it.each<[string[], Record<string, string>, string]>([
    [["xx-XX"], {}, "xx"],
    [["fr"], {}, "en"],
    [["xx"], { "picturesque.language": "yy" }, "yy"],
    [["xx"], { "picturesque.language": "gone" }, "xx"],
  ])("system %j with saved %j speaks %s", (preferred, saved, language) => {
    const i18n = new I18n(languages, () => preferred, memoryStorage(saved));
    expect(i18n.language).toBe(language);
  });

  it("translates and falls back to English per key", () => {
    const i18n = new I18n(languages, () => ["xx"], null);
    expect(i18n.t("language.system", { name: "Xx" })).toBe("System: Xx");
    i18n.choose("yy");
    expect(i18n.t("language.system", { name: "Yy" })).toBe(
      "Same as the system (Yy)",
    );
  });

  it("remembers the chosen language and forgets it to follow the system", () => {
    const storage = memoryStorage();
    const i18n = new I18n(languages, () => ["en"], storage);
    i18n.choose("xx");
    expect(storage.items.get("picturesque.language")).toBe("xx");
    expect(new I18n(languages, () => ["en"], storage).language).toBe("xx");
    i18n.choose(null);
    expect(storage.items.has("picturesque.language")).toBe(false);
    expect(i18n.language).toBe("en");
  });
});

describe("I18n.parts", () => {
  it("takes tags from the message, never from a value", () => {
    const i18n = new I18n(languages, () => ["en"], null);
    expect(
      i18n.parts("settings.inFolder", { folder: "a</code><em>b" }),
    ).toEqual([
      { text: "You are culling ", tag: null },
      { text: "a</code><em>b", tag: "code" },
      {
        text: " in place. The library folder and its folder structure apply when you go back to the library; every other setting applies everywhere.",
        tag: null,
      },
    ]);
  });
});

describe("t() parameters are checked against English", () => {
  it("compiles only with the right parameters", () => {
    const i18n = new I18n(languages, () => ["en"], null);
    expect(i18n.t("settings.save")).toBe("Save");
    // @ts-expect-error: the message needs {name}.
    expect(i18n.t("language.system")).toBe("Same as the system ({name})");
    // @ts-expect-error: a plural message needs `count`.
    i18n.t("settings.taste.picks", {});
    // @ts-expect-error: no such parameter.
    i18n.t("settings.save", { name: "x" });
  });
});
