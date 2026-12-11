import { describe, expect, it } from "vitest";

/**
 * Guard for translations (ADR-0020): every text a component shows comes
 * from the catalog through `t()` or `T`. This finds English written
 * straight into markup: text between tags, and the text attributes that
 * people read or hear.
 */

const SOURCES = import.meta.glob<string>("/src/**/*.svelte", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Names and examples that read the same in every language. */
const ALLOWED = new Set([
  "Ollama",
  "RAW",
  "IMG_0042.xmp (Lightroom, Bridge)",
  "IMG_0042.CR3.xmp (darktable, digiKam)",
]);

const ATTRIBUTES = ["title", "aria-label", "placeholder", "alt", "label"];

/** Drops `{…}` expressions, nested braces included. */
function withoutExpressions(markup: string): string {
  let out = "";
  let depth = 0;
  for (const ch of markup) {
    if (ch === "{") depth++;
    else if (ch === "}") depth = Math.max(0, depth - 1);
    else if (depth === 0) out += ch;
  }
  return out;
}

/** Hard-coded text in one component's markup. */
function hardcodedText(source: string): string[] {
  const markup = withoutExpressions(
    source.replace(
      /<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>|<!--[\s\S]*?-->/g,
      "",
    ),
  );
  const found: string[] = [];
  for (const m of markup.matchAll(/>([^<>]*)</g)) {
    const text = m[1]!.replace(/\s+/g, " ").trim();
    if (/[A-Za-z]{2}/.test(text)) found.push(text);
  }
  const attr = new RegExp(
    `\\s(?:${ATTRIBUTES.join("|")})="([^"]*[A-Za-z]{2}[^"]*)"`,
    "g",
  );
  for (const m of markup.matchAll(attr)) found.push(m[1]!);
  return found.filter((text) => !ALLOWED.has(text));
}

describe("hardcodedText", () => {
  it.each([
    ["<p>Hello there</p>", ["Hello there"]],
    ['<button title="Close it">x</button>', ["Close it"]],
    ['<p>{t("a.b", { n: count })}</p>', []],
    ["<p>{count} × {total}</p>", []],
    ['<script>const x = "Hidden text";</script><p>RAW</p>', []],
    ['<img alt={t("a.b")} src="x.png" />', []],
    ["<!-- A comment --><div></div>", []],
  ])("finds the text in %s", (source, expected) => {
    expect(hardcodedText(source)).toEqual(expected);
  });
});

describe("components", () => {
  it("are scanned", () => {
    expect(Object.keys(SOURCES).length).toBeGreaterThanOrEqual(40);
  });

  it.each(Object.entries(SOURCES))(
    "%s shows no hard-coded text",
    (_path, source) => {
      expect(hardcodedText(source)).toEqual([]);
    },
  );
});
