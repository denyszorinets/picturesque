import type { Message } from "./format";
import { en } from "./messages/en";

export type MessageKey = keyof typeof en;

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
};

export { en as sourceMessages };
