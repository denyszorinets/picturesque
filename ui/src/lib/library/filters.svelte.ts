import { t, type MessageKey } from "../i18n";
import { SvelteSet } from "svelte/reactivity";
import type { CameraKey, PhotoQuery, PhotoSort, PhotoSummary } from "../api";
import { personLabel } from "./person-names.svelte";

type Flag = PhotoSummary["flag"];

/** A place filter: a country, optionally narrowed to a city. */
export interface PlaceFilter {
  country_code: string;
  city?: string;
  label: string;
}

/** An active filter shown as a removable chip. */
export interface Chip {
  label: string;
  clear: () => void;
}

const STORAGE_KEY = "picturesque.library.filters";
/** The timeline order, kept across runs and folders. */
const SORT_KEY = "picturesque.library.sort";
const FLAG_LABELS = {
  pick: "filter.flag.pick",
  unflagged: "filter.flag.unflagged",
  reject: "filter.flag.reject",
} as const satisfies Record<Flag, MessageKey>;

/** A technical score that can be filtered on. */
export type Score =
  "sharpness" | "exposure" | "noise" | "aesthetic" | "critique";

export const SCORE_LABELS = {
  sharpness: "filter.score.sharpness",
  exposure: "filter.score.exposure",
  noise: "filter.score.noise",
  aesthetic: "filter.score.aesthetic",
  critique: "filter.score.critique",
} as const satisfies Record<Score, MessageKey>;

interface Saved {
  from: string;
  to: string;
  flags: Flag[];
  autoPicked: boolean;
  minRating: number;
  camera: CameraKey | null;
  lens: string | null;
  place: PlaceFilter | null;
  minScores: Record<Score, number>;
  bestOnly: boolean;
  hideClosedEyes: boolean;
  people: boolean | null;
  person: number | null;
  search: string;
  stacked: boolean;
  sort: PhotoSort;
}

const NO_SCORES: Record<Score, number> = {
  sharpness: 0,
  exposure: 0,
  noise: 0,
  aesthetic: 0,
  critique: 0,
};

/** The library's filters. Kept for the session (sessionStorage). */
export class Filters {
  from = $state("");
  to = $state("");
  flags = $state<Flag[]>([]);
  /** Auto-picked photos; with flags, photos matching either. */
  autoPicked = $state(false);
  minRating = $state(0);
  camera = $state<CameraKey | null>(null);
  cameraLabel = $state("");
  lens = $state<string | null>(null);
  place = $state<PlaceFilter | null>(null);
  /** Minimum technical scores, 0–1 (0: any). */
  minScores = $state<Record<Score, number>>({ ...NO_SCORES });
  /** Hide series members other than the best photo. */
  bestOnly = $state(false);
  /** Hide photos where someone has closed eyes. */
  hideClosedEyes = $state(false);
  /** Only photos with (`true`) or without (`false`) people. */
  people = $state<boolean | null>(null);
  /** Only photos of this person (`people`). */
  person = $state<number | null>(null);
  /** A description to search for; results replace the timeline. */
  search = $state("");
  /** Timeline order. Not a filter: kept by `clear`. */
  sort = $state<PhotoSort>("captured_desc");
  /** Show each series as its best photo. Not a filter: kept by `clear`. */
  stacked = $state(false);
  /** Stacked series shown in full; not saved. */
  readonly expanded = new SvelteSet<number>();

  constructor(
    private readonly storage: Pick<
      Storage,
      "getItem" | "setItem"
    > | null = sessionStorageOrNull(),
    /** Where the sort order is kept for good (the filters last one run). */
    private readonly remembered: Pick<
      Storage,
      "getItem" | "setItem"
    > | null = null,
  ) {
    try {
      const sort = this.remembered?.getItem(SORT_KEY);
      if (sort) this.sort = sort as PhotoSort;
    } catch {
      // Unreadable: the default order.
    }
    try {
      const saved = JSON.parse(
        this.storage?.getItem(STORAGE_KEY) ?? "null",
      ) as Partial<Saved> | null;
      if (saved) {
        this.from = saved.from ?? "";
        this.to = saved.to ?? "";
        this.flags = saved.flags ?? [];
        this.autoPicked = saved.autoPicked ?? false;
        this.minRating = saved.minRating ?? 0;
        this.camera = saved.camera ?? null;
        this.lens = saved.lens ?? null;
        this.place = saved.place ?? null;
        this.minScores = { ...NO_SCORES, ...saved.minScores };
        this.bestOnly = saved.bestOnly ?? false;
        this.search = saved.search ?? "";
        this.hideClosedEyes = saved.hideClosedEyes ?? false;
        this.people = saved.people ?? null;
        this.person = saved.person ?? null;
        this.stacked = saved.stacked ?? false;
        this.sort = saved.sort ?? "captured_desc";
      }
    } catch {
      // Unreadable saved filters: start without filters.
    }
  }

  /** The filters as a `query_photos` query (without paging). */
  toQuery(): PhotoQuery {
    const q: PhotoQuery = {};
    if (this.from) q.from = this.from;
    if (this.to) q.to = this.to;
    if (this.flags.length > 0) q.flags = [...this.flags];
    if (this.autoPicked) q.auto_picked = true;
    if (this.minRating > 0) q.min_rating = this.minRating;
    if (this.camera) q.camera = { ...this.camera };
    if (this.lens) q.lens = this.lens;
    if (this.place) {
      q.country_code = this.place.country_code;
      if (this.place.city) q.city = this.place.city;
    }
    if (this.minScores.sharpness > 0)
      q.min_sharpness = this.minScores.sharpness;
    if (this.minScores.exposure > 0) q.min_exposure = this.minScores.exposure;
    if (this.minScores.noise > 0) q.min_noise = this.minScores.noise;
    if (this.minScores.aesthetic > 0)
      q.min_aesthetic = this.minScores.aesthetic;
    if (this.minScores.critique > 0) q.min_critique = this.minScores.critique;
    if (this.hideClosedEyes) q.hide_closed_eyes = true;
    if (this.people !== null) q.people = this.people;
    if (this.person !== null) q.person = this.person;
    if (this.bestOnly) q.best_only = true;
    if (this.sort !== "captured_desc") q.sort = this.sort;
    if (this.stacked) {
      q.collapse_series = true;
      if (this.expanded.size > 0)
        q.expanded_series = [...this.expanded].sort((a, b) => a - b);
    }
    return q;
  }

  get active(): boolean {
    return this.chips.length > 0;
  }

  get chips(): Chip[] {
    const chips: Chip[] = [];
    if (this.from || this.to) {
      const label =
        this.from && this.to
          ? t("filter.chip.range", { from: this.from, to: this.to })
          : this.from
            ? t("filter.chip.from", { from: this.from })
            : t("filter.chip.until", { to: this.to });
      chips.push({ label, clear: () => ((this.from = ""), (this.to = "")) });
    }
    for (const flag of this.flags) {
      chips.push({
        label: t(FLAG_LABELS[flag]),
        clear: () => this.toggleFlag(flag),
      });
    }
    if (this.autoPicked)
      chips.push({
        label: t("filter.chip.auto"),
        clear: () => (this.autoPicked = false),
      });
    if (this.minRating > 0)
      chips.push({
        label: t("filter.chip.rating", { stars: "★".repeat(this.minRating) }),
        clear: () => (this.minRating = 0),
      });
    if (this.camera)
      chips.push({
        label: this.cameraLabel || this.camera.model,
        clear: () => (this.camera = null),
      });
    if (this.lens)
      chips.push({ label: this.lens, clear: () => (this.lens = null) });
    if (this.place)
      chips.push({ label: this.place.label, clear: () => (this.place = null) });
    for (const score of Object.keys(SCORE_LABELS) as Score[]) {
      const min = this.minScores[score];
      if (min > 0)
        chips.push({
          label: t("filter.chip.score", {
            score: t(SCORE_LABELS[score]),
            percent: Math.round(min * 100),
          }),
          clear: () => (this.minScores = { ...this.minScores, [score]: 0 }),
        });
    }
    if (this.bestOnly)
      chips.push({
        label: t("filter.chip.best"),
        clear: () => (this.bestOnly = false),
      });
    if (this.hideClosedEyes)
      chips.push({
        label: t("filter.chip.eyes"),
        clear: () => (this.hideClosedEyes = false),
      });
    if (this.people !== null)
      chips.push({
        label: this.people
          ? t("filter.chip.people")
          : t("filter.chip.noPeople"),
        clear: () => (this.people = null),
      });
    if (this.person !== null)
      chips.push({
        label: personLabel(this.person),
        clear: () => (this.person = null),
      });
    if (this.search)
      chips.push({
        label: t("filter.chip.search", { search: this.search }),
        clear: () => (this.search = ""),
      });
    return chips;
  }

  toggleFlag(flag: Flag): void {
    this.flags = this.flags.includes(flag)
      ? this.flags.filter((f) => f !== flag)
      : [...this.flags, flag];
  }

  /** Expands a stacked series, or stacks it again. */
  toggleExpanded(seriesId: number): void {
    if (!this.expanded.delete(seriesId)) this.expanded.add(seriesId);
  }

  clear(): void {
    this.from = "";
    this.to = "";
    this.flags = [];
    this.autoPicked = false;
    this.minRating = 0;
    this.camera = null;
    this.lens = null;
    this.place = null;
    this.minScores = { ...NO_SCORES };
    this.bestOnly = false;
    this.hideClosedEyes = false;
    this.people = null;
    this.person = null;
    this.search = "";
  }

  /** Saves the filters for the rest of the session. */
  save(): void {
    const saved: Saved = {
      from: this.from,
      to: this.to,
      flags: this.flags,
      autoPicked: this.autoPicked,
      minRating: this.minRating,
      camera: this.camera,
      lens: this.lens,
      place: this.place,
      minScores: this.minScores,
      bestOnly: this.bestOnly,
      hideClosedEyes: this.hideClosedEyes,
      people: this.people,
      person: this.person,
      search: this.search,
      stacked: this.stacked,
      sort: this.sort,
    };
    try {
      this.storage?.setItem(STORAGE_KEY, JSON.stringify(saved));
    } catch {
      // Storage may be unavailable (private mode); filters still work.
    }
    try {
      this.remembered?.setItem(SORT_KEY, this.sort);
    } catch {
      // The order is then forgotten when the app closes.
    }
  }
}

/** Browser storage that outlives the run, or `null` without it. */
export function persistentStorageOrNull(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

function sessionStorageOrNull(): Storage | null {
  try {
    return typeof sessionStorage === "undefined" ? null : sessionStorage;
  } catch {
    return null;
  }
}
