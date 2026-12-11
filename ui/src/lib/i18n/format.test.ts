import { describe, expect, it } from "vitest";
import {
  fill,
  matchLanguage,
  render,
  segments,
  type Message,
  type Params,
  type Segment,
} from "./format";

const photos: Message = { one: "{count} photo", other: "{count} photos" };

describe("render", () => {
  it.each<[string, Message, Params, string]>([
    ["en", "Settings", {}, "Settings"],
    ["en", "Hello, {name}", { name: "Olena" }, "Hello, Olena"],
    ["en", photos, { count: 1 }, "1 photo"],
    ["en", photos, { count: 2 }, "2 photos"],
    ["en", photos, { count: 12000 }, "12,000 photos"],
    ["de", photos, { count: 12000 }, "12.000 photos"],
    ["en", "{missing} stays", {}, "{missing} stays"],
    [
      "uk",
      { one: "{count} фото", few: "{count} фото", other: "{count} фото" },
      { count: 3 },
      "3 фото",
    ],
    ["uk", { other: "інше" }, { count: 3 }, "інше"],
  ])("%s %j %j", (locale, message, params, text) => {
    expect(render(locale, message, params)).toBe(text);
  });
});

describe("matchLanguage", () => {
  it.each<[string[], string]>([
    [["en-US"], "en"],
    [["uk-UA", "en"], "uk"],
    [["de-DE", "uk"], "uk"],
    [["fr"], "en"],
    [[], "en"],
    [["pt-BR"], "pt-BR"],
    [["pt-PT"], "pt-BR"],
  ])("%j → %s", (preferred, language) => {
    expect(matchLanguage(preferred, ["en", "uk", "pt-BR"], "en")).toBe(
      language,
    );
  });
});

describe("segments", () => {
  it.each<[string, Segment[]]>([
    ["plain", [{ text: "plain", tag: null }]],
    [
      "Press <kbd>A</kbd> now",
      [
        { text: "Press ", tag: null },
        { text: "A", tag: "kbd" },
        { text: " now", tag: null },
      ],
    ],
    [
      "<strong>copied</strong> to <code>~/Pictures</code>",
      [
        { text: "copied", tag: "strong" },
        { text: " to ", tag: null },
        { text: "~/Pictures", tag: "code" },
      ],
    ],
    ["<script>x</script>", [{ text: "<script>x</script>", tag: null }]],
    ["<kbd>open", [{ text: "<kbd>open", tag: null }]],
    ["", []],
  ])("%j", (text, expected) => {
    expect(segments(text)).toEqual(expected);
  });
});

describe("fill", () => {
  it("formats numbers but leaves strings as given", () => {
    expect(fill("en", "{year} · {count}", { year: "2024", count: 2024 })).toBe(
      "2024 · 2,024",
    );
  });
});
