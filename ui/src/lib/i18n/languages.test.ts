import { describe, expect, it } from "vitest";
import { INLINE_TAGS, type Message } from "./format";
import { LANGUAGES, sourceMessages, type MessageKey } from "./languages";

/** Every text of a message: itself, or each of its plural forms. */
function texts(message: Message): string[] {
  return typeof message === "string" ? [message] : Object.values(message);
}

function placeholders(message: Message): string[] {
  const names = texts(message).flatMap((text) =>
    [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]!),
  );
  return [...new Set(names)].sort();
}

/** The tags of a text, in order, or null when one is unknown or
 * unbalanced. */
function tags(text: string): string[] | null {
  const found: string[] = [];
  const open: string[] = [];
  for (const [, closing, name] of text.matchAll(/<(\/?)(\w+)>/g)) {
    if (!(INLINE_TAGS as readonly string[]).includes(name!)) return null;
    if (closing) {
      if (open.pop() !== name) return null;
    } else {
      if (open.length > 0) return null; // tags do not nest
      open.push(name!);
      found.push(name!);
    }
  }
  return open.length === 0 ? found : null;
}

const translated = Object.entries(LANGUAGES).flatMap(([code, language]) =>
  Object.entries(language.messages).map(
    ([key, message]) => [code, key as MessageKey, message] as const,
  ),
);

describe("message catalogs", () => {
  it.each(translated)("%s %s matches English", (_code, key, message) => {
    const english = sourceMessages[key];
    expect(english, "a key English does not have").toBeDefined();
    expect(placeholders(message)).toEqual(placeholders(english));
    if (typeof message !== "string") expect(message.other).toBeTruthy();
    for (const text of texts(message)) {
      expect(tags(text), text).not.toBeNull();
    }
    // A plural message stays plural: it needs `count` to choose a form.
    expect(typeof message).toBe(typeof english);
  });

  it.each(Object.keys(sourceMessages) as MessageKey[])(
    "English %s uses only balanced inline tags",
    (key) => {
      for (const text of texts(sourceMessages[key])) {
        expect(tags(text), text).not.toBeNull();
      }
    },
  );
});
