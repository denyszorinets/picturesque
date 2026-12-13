import type { PersonView, PhotoQuery } from "../api";
import { rememberNames } from "./person-names.svelte";

/** At most this many people are shown. */
export const MAX_SHOWN = 12;

/**
 * The people in the photos the filters show, for choosing one. The person
 * filter itself is left out, so the list stays put while one is chosen.
 */
export class PeopleInView {
  list = $state.raw<PersonView[]>([]);
  #request = 0;
  #query: PhotoQuery = {};

  constructor(
    private readonly load: (filter: PhotoQuery) => Promise<PersonView[]>,
  ) {}

  /** Loads the people for `query`; the latest call wins. */
  async refresh(query: PhotoQuery): Promise<void> {
    this.#query = query;
    const request = ++this.#request;
    const filter: PhotoQuery = { ...query };
    delete filter.person;
    let list: PersonView[];
    try {
      list = await this.load(filter);
    } catch {
      // People are a convenience: without them the panel just lacks the row.
      list = [];
    }
    if (request !== this.#request) return;
    rememberNames(list);
    this.list = list.slice(0, MAX_SHOWN);
  }

  /** Loads the people again for the last query, after a change. */
  reload(): Promise<void> {
    return this.refresh(this.#query);
  }
}

/**
 * Style placing a photo inside a square so its face fills it: the image is
 * scaled so the face's width fills the square, then shifted to the face.
 */
export function faceCrop(face: PersonView["face"]): string {
  if (!face || face.width <= 0) return "width: 100%";
  const pct = (n: number) => `${(n * 100).toFixed(2)}%`;
  return (
    `width: ${pct(1 / face.width)}; ` +
    `transform: translate(-${pct(face.x)}, -${pct(face.y)})`
  );
}
