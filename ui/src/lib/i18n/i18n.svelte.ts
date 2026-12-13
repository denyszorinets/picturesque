import {
  choose,
  fill,
  matchLanguage,
  segments,
  type Params,
  type Segment,
} from "./format";
import {
  LANGUAGES,
  SOURCE_LANGUAGE,
  sourceMessages,
  type ArgsOf,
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
    this.chosen =
      saved !== null && Object.hasOwn(languages, saved) ? saved : null;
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
      language !== null && Object.hasOwn(this.languages, language)
        ? language
        : null;
    if (this.chosen === null) this.storage?.removeItem(STORAGE_KEY);
    else this.storage?.setItem(STORAGE_KEY, this.chosen);
  }

  /** The text of `key` in the current language, English when the
   * translation lacks it. */
  t<K extends MessageKey>(key: K, ...args: ArgsOf<K>): string {
    const params: Params = args[0] ?? {};
    return fill(this.language, this.text(key, params), params);
  }

  /** `t()` split into plain and tagged runs, for the `T` component: tags
   * come from the message, never from a parameter's value. */
  parts<K extends MessageKey>(key: K, ...args: ArgsOf<K>): Segment[] {
    const params: Params = args[0] ?? {};
    return segments(this.text(key, params)).map((part) => ({
      ...part,
      text: fill(this.language, part.text, params),
    }));
  }

  private text(key: MessageKey, params: Params): string {
    const language = this.language;
    const message =
      this.languages[language]?.messages[key] ?? sourceMessages[key];
    return choose(language, message, params);
  }
}

export const i18n = new I18n(
  LANGUAGES,
  () => (typeof navigator === "undefined" ? [] : navigator.languages),
  typeof localStorage === "undefined" ? null : localStorage,
);

/** Shorthand for `i18n.t`; reactive in templates and `$derived`. */
export function t<K extends MessageKey>(key: K, ...args: ArgsOf<K>): string {
  return i18n.t(key, ...args);
}
