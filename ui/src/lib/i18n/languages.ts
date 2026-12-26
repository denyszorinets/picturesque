import type { Message } from "./format";
import { en } from "./messages/en";
import { zhHans } from "./messages/zh-Hans";

type English = typeof en;
export type MessageKey = keyof English;

/** The `{name}` placeholders of a text. */
type Placeholders<S> = S extends `${string}{${infer Name}}${infer Rest}`
  ? Name | Placeholders<Rest>
  : never;

/** Every text of a message: itself, or each of its plural forms. */
type Texts<M> = M extends string ? M : M[keyof M];

/** The parameters the English message of `K` needs; a plural message
 * always needs `count`. */
export type ParamsOf<K extends MessageKey> = {
  [P in Placeholders<Texts<English[K]>>]: P extends "count"
    ? number
    : string | number;
} & (English[K] extends string ? unknown : { count: number });

/** `t()`'s arguments after the key: none when the message has no
 * placeholders, else exactly its parameters. */
export type ArgsOf<K extends MessageKey> = keyof ParamsOf<K> extends never
  ? []
  : [params: ParamsOf<K>];

/** A translation: any key it lacks falls back to English. */
export type Catalog = Partial<Record<MessageKey, Message>>;

export type Language = {
  /** The language's own name for itself, e.g. "Українська". */
  name: string;
  messages: Catalog;
};

export const SOURCE_LANGUAGE = "en";

/** The interface languages, by BCP 47 code. Add a translation here
 * (docs/development/translations.rst). */
export const LANGUAGES: Record<string, Language> = {
  en: { name: "English", messages: en },
  "zh-Hans": { name: "简体中文", messages: zhHans },
};

export { en as sourceMessages };
