/** Message lookup without state: plural choice and `{name}` placeholders.
 * `i18n.svelte.ts` binds it to the current language. */

/** A message: plain text, or one text per plural category of the
 * `count` parameter (`Intl.PluralRules`); `other` is always there. */
export type Message =
  string | ({ other: string } & Partial<Record<Intl.LDMLPluralRule, string>>);

export type Params = Record<string, string | number>;

const pluralRules = new Map<string, Intl.PluralRules>();
const numberFormats = new Map<string, Intl.NumberFormat>();

/** One formatter per locale: tiles call `t()` on every render. */
function cached<T>(cache: Map<string, T>, locale: string, make: () => T): T {
  let value = cache.get(locale);
  if (value === undefined) {
    value = make();
    cache.set(locale, value);
  }
  return value;
}

/** The text of `message` for `params.count`: its plural form in `locale`,
 * placeholders not yet filled in. */
export function choose(
  locale: string,
  message: Message,
  params: Params = {},
): string {
  if (typeof message === "string") return message;
  const count = typeof params.count === "number" ? params.count : 0;
  const rules = cached(pluralRules, locale, () => new Intl.PluralRules(locale));
  return message[rules.select(count)] ?? message.other;
}

/** Fills in `{name}` placeholders; numbers are grouped for `locale`, so
 * pass years, ids and ports as strings. An unknown placeholder stays as
 * written, so a mistake shows instead of vanishing. */
export function fill(
  locale: string,
  text: string,
  params: Params = {},
): string {
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const value = params[name];
    if (value === undefined) return whole;
    if (typeof value === "string") return value;
    return cached(
      numberFormats,
      locale,
      () => new Intl.NumberFormat(locale),
    ).format(value);
  });
}

/** `choose`, then `fill`. */
export function render(
  locale: string,
  message: Message,
  params: Params = {},
): string {
  return fill(locale, choose(locale, message, params), params);
}

/** The best of `available` languages for the user's `preferred` ones
 * (`navigator.languages`): an exact match, then the same base language
 * ("uk-UA" → "uk"), else `fallback`. */
export function matchLanguage(
  preferred: readonly string[],
  available: readonly string[],
  fallback: string,
): string {
  const lower = available.map((a) => a.toLowerCase());
  for (const want of preferred) {
    const exact = lower.indexOf(want.toLowerCase());
    if (exact >= 0) return available[exact]!;
    const base = want.toLowerCase().split("-")[0]!;
    const same = lower.findIndex((a) => a.split("-")[0] === base);
    if (same >= 0) return available[same]!;
  }
  return fallback;
}

/** The inline tags a message may use around words, so a translation can
 * move them: `<strong>`, `<em>`, `<code>`, `<kbd>`. Nothing else is
 * markup; the text is never parsed as HTML. */
export const INLINE_TAGS = ["strong", "em", "code", "kbd"] as const;
export type InlineTag = (typeof INLINE_TAGS)[number];

export type Segment = { text: string; tag: InlineTag | null };

/** Splits a message's text into plain and tagged runs; split before
 * filling in placeholders, so a value (a folder name) is never markup. Tags do not nest;
 * an unknown or unclosed tag stays as text. */
export function segments(text: string): Segment[] {
  const out: Segment[] = [];
  const pattern = new RegExp(`<(${INLINE_TAGS.join("|")})>(.*?)</\\1>`, "gs");
  let at = 0;
  for (const match of text.matchAll(pattern)) {
    if (match.index > at)
      out.push({ text: text.slice(at, match.index), tag: null });
    out.push({ text: match[2]!, tag: match[1] as InlineTag });
    at = match.index + match[0].length;
  }
  if (at < text.length) out.push({ text: text.slice(at), tag: null });
  return out;
}
