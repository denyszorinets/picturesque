import { describe, expect, it } from "vitest";

/**
 * Guard for translations (ADR-0020): every text a component shows comes
 * from the catalog through `t()` or `T`. This finds English written
 * straight into markup: text between tags, the text attributes that
 * people read or hear, and sentences in string literals of the markup's
 * expressions (`{busy ? "Saving…" : …}`).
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

/** Key names compared with `KeyboardEvent.key`, never shown. */
const KEY_NAMES = new Set(["Escape", "Enter", "Home", "End", "Tab"]);

const ATTRIBUTES = ["title", "aria-label", "placeholder", "alt", "label"];

/** Splits markup into the text outside `{…}` and the expressions inside,
 * nested braces included. */
function splitExpressions(markup: string): {
  text: string;
  expressions: string[];
} {
  let text = "";
  let current = "";
  const expressions: string[] = [];
  let depth = 0;
  for (const ch of markup) {
    if (ch === "{") {
      if (depth++ > 0) current += ch;
    } else if (ch === "}") {
      depth = Math.max(0, depth - 1);
      if (depth > 0) current += ch;
      else {
        expressions.push(current);
        current = "";
      }
    } else if (depth > 0) current += ch;
    else text += ch;
  }
  return { text, expressions };
}

/** A string literal that reads as text: words with spaces, a capitalised
 * word, or an ellipsis. Keys, icon names and CSS values do not. */
function looksLikeText(literal: string): boolean {
  if (!/[A-Za-z]{2}/.test(literal) || KEY_NAMES.has(literal)) return false;
  return (
    /[A-Za-z]{2,} +[A-Za-z]/.test(literal) ||
    /^[A-Z][a-z]/.test(literal) ||
    literal.endsWith("…")
  );
}

/** Hard-coded text in one component's markup. */
function hardcodedText(source: string): string[] {
  const { text: markup, expressions } = splitExpressions(
    source.replace(
      /<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>|<!--[\s\S]*?-->/g,
      "",
    ),
  );
  const found: string[] = [];
  for (const expression of expressions)
    for (const m of expression.matchAll(/"([^"\n]*)"|'([^'\n]*)'|`([^`]*)`/g)) {
      const literal = m[1] ?? m[2] ?? m[3] ?? "";
      if (looksLikeText(literal)) found.push(literal);
    }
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
    ['<p>{busy ? "Saving…" : t("a.b")}</p>', ["Saving…"]],
    ["<p title={`${n} photos left`}></p>", ["${n} photos left"]],
    ['<p>{ok ? "Done" : "x"}</p>', ["Done"]],
    ['<Icon name={open ? "folder-open" : "photo"} />', []],
    ['<p>{e.key === "Escape" ? t("a.b") : ""}</p>', []],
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
