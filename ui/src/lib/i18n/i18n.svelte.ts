import { matchLanguage, render, type Params } from "./format";
import {
  LANGUAGES,
  SOURCE_LANGUAGE,
  sourceMessages,
  type Language,
  type MessageKey,
} from "./languages";

const STORAGE_KEY = "picturesque.language";

type Storage = Pick<globalThis.Storage, "getItem" | "setItem" | "removeItem">;

/** The interface language: the system's unless the user chose one in
 * Settings (kept in `localStorage`, a preference of this UI only). */
export class I18n {
  /** The language the user chose, or null to follow the system. */
  chosen = $state<string | null>(null);

  constructor(
    private readonly languages: Record<string, Language>,
    private readonly preferred: () => readonly string[],
    private readonly storage: Storage | null,
  ) {
    const saved = storage?.getItem(STORAGE_KEY) ?? null;
    this.chosen = saved !== null && saved in languages ? saved : null;
  }

  /** The system's language among the available ones. */
  get system(): string {
    return matchLanguage(
      this.preferred(),
      Object.keys(this.languages),
      SOURCE_LANGUAGE,
    );
  }

  get language(): string {
    return this.chosen ?? this.system;
  }

  choose(language: string | null): void {
    this.chosen =
      language !== null && language in this.languages ? language : null;
    if (this.chosen === null) this.storage?.removeItem(STORAGE_KEY);
    else this.storage?.setItem(STORAGE_KEY, this.chosen);
  }

  /** The text of `key` in the current language, English when the
   * translation lacks it. */
  t(key: MessageKey, params?: Params): string {
    const language = this.language;
    const message =
      this.languages[language]?.messages[key] ?? sourceMessages[key];
    return render(language, message, params);
  }
}

export const i18n = new I18n(
  LANGUAGES,
  () => (typeof navigator === "undefined" ? [] : navigator.languages),
  typeof localStorage === "undefined" ? null : localStorage,
);

/** Shorthand for `i18n.t`; reactive in templates and `$derived`. */
export function t(key: MessageKey, params?: Params): string {
  return i18n.t(key, params);
}
