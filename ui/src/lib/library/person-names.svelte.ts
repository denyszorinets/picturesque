import { SvelteMap } from "svelte/reactivity";
import { t } from "../i18n";

/**
 * Names of people as last seen, shared by the people panel, the loupe and
 * the filter chip, so a rename shows everywhere at once. `null` means the
 * person is known to have no name.
 */
const names = new SvelteMap<number, string | null>();

/** Remembers the names of people the backend reported. */
export function rememberNames(
  people: readonly { id: number; name: string | null }[],
): void {
  for (const p of people) names.set(p.id, p.name);
}

/** Remembers a name just saved (blank clears it). */
export function setName(id: number, name: string | null): void {
  names.set(id, name?.trim() || null);
}

/** The person's name, as last seen, or `fallback` when not seen yet. */
export function personName(
  id: number,
  fallback: string | null = null,
): string | null {
  return names.has(id) ? (names.get(id) ?? null) : fallback;
}

/** The person's name, or "Person 12" without one. */
export function personLabel(
  id: number,
  fallback: string | null = null,
): string {
  return (
    personName(id, fallback) ?? t("filter.chip.person", { id: String(id) })
  );
}

/** Forgets every name (tests). */
export function forgetNames(): void {
  names.clear();
}
