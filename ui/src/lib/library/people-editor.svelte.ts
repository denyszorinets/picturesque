import type { PersonView } from "../api";
import { personName, setName } from "./person-names.svelte";

/** What the editor asks of the backend. */
export interface PeopleCommands {
  rename(id: number, name: string | null): Promise<void>;
  merge(into: number, from: number[]): Promise<void>;
  unmerge(id: number): Promise<void>;
}

/** A merge that can still be undone. */
export interface LastMerge {
  into: number;
  from: number[];
}

/**
 * Naming and merging the people of the people panel. A merge starts from
 * the chosen person: the user picks the other faces of the same person,
 * then confirms, and is asked again when more than one of them has a name,
 * since only the chosen person's name stays shown.
 */
export class PeopleEditor {
  /** People picked to merge into the chosen one; `null` outside a merge. */
  merging = $state.raw<number[] | null>(null);
  /** The merge waits for a second confirmation (several names). */
  confirming = $state(false);
  last = $state.raw<LastMerge | null>(null);
  error = $state<string | null>(null);
  busy = $state(false);

  constructor(
    private readonly commands: PeopleCommands,
    /** Loads the people again after a change. */
    private readonly reload: () => Promise<void>,
  ) {}

  async rename(id: number, name: string): Promise<void> {
    const clean = name.trim() || null;
    if (clean === personName(id)) return;
    await this.#run(async () => {
      await this.commands.rename(id, clean);
      setName(id, clean);
    });
  }

  startMerge(): void {
    this.merging = [];
    this.confirming = false;
    this.error = null;
  }

  cancelMerge(): void {
    this.merging = null;
    this.confirming = false;
  }

  /** Picks or unpicks a person to merge. */
  toggle(id: number): void {
    if (!this.merging) return;
    this.merging = this.merging.includes(id)
      ? this.merging.filter((p) => p !== id)
      : [...this.merging, id];
    this.confirming = false;
  }

  /** Whether more than one of the people to merge has a name. */
  namesClash(into: number, people: readonly PersonView[]): boolean {
    const ids = [into, ...(this.merging ?? [])];
    const named = ids.filter(
      (id) => personName(id, people.find((p) => p.id === id)?.name) !== null,
    );
    return named.length > 1;
  }

  /** Merges the picked people into `into`; asks first when names clash. */
  async merge(into: number, people: readonly PersonView[]): Promise<boolean> {
    const from = this.merging ?? [];
    if (from.length === 0) return false;
    if (this.namesClash(into, people) && !this.confirming) {
      this.confirming = true;
      return false;
    }
    return this.#run(async () => {
      await this.commands.merge(into, from);
      this.merging = null;
      this.confirming = false;
      this.last = { into, from };
    });
  }

  /** Undoes the last merge. */
  async undo(): Promise<boolean> {
    const last = this.last;
    if (!last) return false;
    return this.#run(async () => {
      for (const id of last.from) await this.commands.unmerge(id);
      this.last = null;
    });
  }

  dismiss(): void {
    this.last = null;
    this.error = null;
  }

  async #run(change: () => Promise<void>): Promise<boolean> {
    this.busy = true;
    this.error = null;
    try {
      await change();
      await this.reload();
      return true;
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      this.busy = false;
    }
  }
}
