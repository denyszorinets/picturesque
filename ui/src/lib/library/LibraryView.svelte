<script lang="ts">
  import { t } from "../i18n";
  import * as api from "../api";
  import { AnalysisProgress } from "./analysis.svelte";
  import { SidecarProgress } from "./sidecars.svelte";
  import { flagForKey } from "./keys";
  import { allPhotos } from "./suggestions";
  import Compare from "./Compare.svelte";
  import ExportDialog from "./ExportDialog.svelte";
  import FinishDialog from "../session/FinishDialog.svelte";
  import DarktableNote from "../session/DarktableNote.svelte";
  import ClearDialog from "../session/ClearDialog.svelte";
  import Tour from "../tour/Tour.svelte";
  import { CULLING_TOUR } from "../tour/steps";
  import { Culling } from "./culling.svelte";
  import FilterPanel from "./FilterPanel.svelte";
  import { Filters, persistentStorageOrNull } from "./filters.svelte";
  import type { Layout } from "./layout";
  import LibraryBar from "./LibraryBar.svelte";
  import LibraryEmpty from "./LibraryEmpty.svelte";
  import { LibraryCursor } from "./library-cursor.svelte";
  import { LibrarySearch } from "./library-search.svelte";
  import Loupe from "./Loupe.svelte";
  import { Selection } from "./selection.svelte";
  import { SeriesActions } from "./series-actions.svelte";
  import { LibraryStore } from "./store.svelte";
  import Timeline from "./Timeline.svelte";

  interface Props {
    /** Opens the import activity. */
    onimport?: () => void;
    /** Opens Settings (to download AI models). */
    onsettings?: () => void;
    /** Opens the setup wizard. */
    onsetup?: () => void;
    /** Whether an output (library) folder is set; importing waits for one. */
    hasLibrary?: boolean;
    /** Whether to show the culling tour (once photos are on screen). */
    tour?: boolean;
    /** Called when the tour is finished or skipped. */
    ontourend?: () => void;
    /** Whether photos are being imported. */
    importing?: boolean;
    store?: LibraryStore;
    selection?: Selection;
    /** Background analysis progress, shared with the header. */
    analysis?: AnalysisProgress;
    /** Whether a folder is culled in place (offers Finish folder). */
    inFolder?: boolean;
    /** The auto-pick colour label from the settings. */
    autoLabel?: api.ColorLabel | null;
    /** Opens the folder menu, to go on with the next folder. */
    onnextfolder?: () => void;
    /** The open folder, and whether clearing it is allowed (ADR-0014). */
    folder?: string | null;
    canClear?: boolean;
  }

  let {
    onimport,
    onsettings,
    onsetup,
    hasLibrary = true,
    tour = false,
    ontourend,
    importing = false,
    store = new LibraryStore(api),
    selection = new Selection(),
    analysis = new AnalysisProgress(api),
    inFolder = false,
    autoLabel = null,
    onnextfolder,
    folder = null,
    canClear = false,
  }: Props = $props();

  let finishing = $state(false);
  let clearing = $state(false);
  let exporting = $state(false);

  const filters = new Filters(undefined, persistentStorageOrNull());
  const sidecars = new SidecarProgress(api);
  let showFilters = $state(true);
  let searchInput = $state<HTMLInputElement>();
  const search = $derived(
    new LibrarySearch(api, store, (text) => t("library.matching", { text })),
  );

  // Reload whenever the filters change; indices change, so selection resets.
  let lastFilter: string | null = null;
  $effect(() => {
    const query = filters.toQuery();
    const text = filters.search;
    const key = JSON.stringify([query, text]);
    if (key === lastFilter) return;
    const first = lastFilter === null;
    lastFilter = key;
    filters.save();
    search.text = text;
    if (!first) selection.clear();
    void search.apply(query, text);
  });

  /** Ids of the selected photos that are loaded. */
  const selectedIds = $derived(
    [...selection.selected]
      .map((i) => store.photos[i]?.id)
      .filter((id): id is number => id !== undefined),
  );

  let layout = $state<Layout>();
  const cursor = $derived(
    new LibraryCursor(store, selection, api, persistentStorageOrNull()),
  );
  const culling = $derived(new Culling(api, store));
  const series = $derived(
    new SeriesActions(api, store, selection, cursor, () => culling),
  );
  // A refresh can drop decided photos (under a filter on decisions) or
  // reorder series: selection and loupe follow their photos.
  $effect(() => {
    store.onreorder = (before, after) => cursor.remap(before, after);
    return () => (store.onreorder = null);
  });
  // A decision changes the counts; under a filter on decisions (flags,
  // auto-picked, rating) it also changes which photos match.
  $effect(() =>
    culling.subscribe(() => {
      const byDecision =
        filters.flags.length > 0 || filters.autoPicked || filters.minRating > 0;
      void (byDecision ? store.refresh() : store.refreshFacets());
    }),
  );

  function decide(change: () => Promise<unknown>, next: boolean) {
    void change();
    if (next) void cursor.advance();
  }

  /** Turns every auto-picked photo into a pick, as one undoable step. */
  async function acceptAutoPicks() {
    try {
      const photos = await allPhotos(api, { auto_picked: true });
      await culling.flagPhotos(photos, "pick");
    } catch (e) {
      culling.error = api.ApiError.from(e).message;
    }
  }

  /** Handles culling keys; returns whether the key was used. */
  function cull(e: KeyboardEvent): boolean {
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (mod && key === "z") {
      void (e.shiftKey ? culling.redo() : culling.undo());
      return true;
    }
    if (mod && key === "y") {
      void culling.redo();
      return true;
    }
    if (mod || e.altKey) return false;
    const inLoupe = cursor.loupe !== null;
    // Shift moves on after the decision; in the loupe, so does
    // Auto-advance.
    const next = e.shiftKey || (inLoupe && cursor.autoAdvance);
    const flag = flagForKey(e.key, inLoupe ? "loupe" : "grid");
    if (flag) {
      const photos = cursor.targets();
      decide(() => culling.flag(photos, flag), next);
      return true;
    }
    if (/^[0-5]$/.test(e.key)) {
      const photos = cursor.targets();
      decide(() => culling.rate(photos, Number(e.key)), next);
      return true;
    }
    return false;
  }

  function onkeydown(e: KeyboardEvent) {
    const target = e.target instanceof Element ? e.target : null;
    if (
      e.defaultPrevented ||
      target?.closest("input, select, textarea, [contenteditable]")
    )
      return;
    // The library is hidden while the Import tab is shown; the compare
    // view handles its own keys.
    if (
      !section?.offsetParent ||
      series.compare ||
      exporting ||
      finishing ||
      clearing
    )
      return;
    const inLoupe = cursor.loupe !== null;
    if (e.key === "/" && !inLoupe) {
      e.preventDefault();
      searchInput?.focus();
      return;
    }
    const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
    let used = cull(e) || (plain && series.key(e.key, e.shiftKey));
    if (!used && !inLoupe) {
      if (e.key === "Enter" && selection.focus !== null) {
        cursor.open(selection.focus);
        used = true;
      } else {
        used = cursor.navigate(e.key, e.shiftKey, layout);
      }
    }
    if (used) e.preventDefault();
  }

  let section: HTMLElement | undefined = $state();

  /** While importing, new photos show up at most this often. */
  const LIVE_REFRESH_MS = 1500;
  let lastImported: number | null = null;
  let liveTimer: ReturnType<typeof setTimeout> | undefined;

  function photosImported() {
    if (liveTimer) return;
    liveTimer = setTimeout(() => {
      liveTimer = undefined;
      void (store.total === 0 ? store.load() : store.refresh());
    }, LIVE_REFRESH_MS);
  }

  $effect(() => {
    // Loading and following events is idempotent, so a shared progress
    // can be followed here too.
    void analysis.load();
    void sidecars.load();
    const unsubscribe = api.onAppEvent((event) => {
      if (event.type === "pipeline_progress") {
        if (event.imported !== lastImported) photosImported();
        lastImported = event.imported;
      } else if (event.type === "series_changed") void store.refresh();
      analysis.handle(event);
      sidecars.handle(event);
    });
    return () => {
      unsubscribe();
      clearTimeout(liveTimer);
    };
  });
</script>

<svelte:window {onkeydown} />

<section class="library" aria-label={t("library.label")} bind:this={section}>
  {#if store.error}
    <p class="error-text" role="alert">{store.error}</p>
  {:else if store.facets && store.total === 0 && !filters.active}
    <LibraryEmpty {importing} {hasLibrary} {inFolder} {onimport} {onsetup} />
  {:else if store.facets}
    {#if inFolder}<DarktableNote />{/if}
    <LibraryBar
      {store}
      facets={store.facets}
      {filters}
      {search}
      {selection}
      {culling}
      {series}
      {sidecars}
      {analysis}
      {selectedIds}
      {inFolder}
      {folder}
      {canClear}
      bind:showFilters
      bind:searchInput
      onexport={() => (exporting = true)}
      onfinish={() => (finishing = true)}
      onclear={() => (clearing = true)}
      {onsettings}
    />
    <div class="body">
      {#if showFilters}
        <aside class="filters">
          <FilterPanel
            {filters}
            facets={store.facets}
            onacceptauto={() => void acceptAutoPicks()}
          />
        </aside>
      {/if}
      <div class="grid">
        {#if store.total === 0}
          <div class="no-match">
            <p class="muted" data-testid="no-match">
              {filters.search
                ? t("library.noMatchSearch", { search: filters.search })
                : t("library.noMatch")}
            </p>
            {#if filters.active}
              <button
                onclick={() => filters.clear()}
                data-testid="no-match-clear">{t("library.clearFilters")}</button
              >
            {/if}
          </div>
        {:else}
          <Timeline
            {store}
            {selection}
            onopen={(i) => cursor.open(i)}
            onlayout={(l) => (layout = l)}
            onvisible={(ids) => analysis.visible(ids)}
            stacked={filters.stacked}
            expanded={filters.expanded}
            onstack={(id) => filters.toggleExpanded(id)}
            showQuality={filters.sort === "quality_desc"}
          />
        {/if}
      </div>
    </div>
    {#if tour && store.total > 0 && cursor.loupe === null && !series.compare && !exporting}
      <Tour steps={CULLING_TOUR} onend={() => ontourend?.()} />
    {/if}
    {#if clearing && folder}
      <ClearDialog
        {folder}
        onclose={() => (clearing = false)}
        oncleared={() => void store.refresh()}
      />
    {/if}
    {#if finishing}
      <FinishDialog
        {autoLabel}
        onclose={() => (finishing = false)}
        onexport={() => (exporting = true)}
        {onnextfolder}
      />
    {/if}
    {#if exporting}
      <ExportDialog
        view={filters.search
          ? { photo_ids: store.photos.map((p) => p.id) }
          : filters.toQuery()}
        viewCount={store.total}
        selected={selectedIds}
        picks={store.facets.flags.find((f) => f.flag === "pick")?.count ?? 0}
        autoPicked={store.facets.auto_picked}
        notRejected={store.facets.flags
          .filter((f) => f.flag !== "reject")
          .reduce((n, f) => n + f.count, 0)}
        {inFolder}
        onclose={() => (exporting = false)}
      />
    {/if}
    {#if series.compare}
      <Compare
        ids={series.compare.ids}
        activeId={series.compare.activeId}
        scores={series.compare.scores}
        {culling}
        onclose={(id) => series.closeCompare(id)}
      />
    {/if}
    {#if cursor.loupe !== null}
      <Loupe
        {store}
        libraryFolder={sidecars.status?.folder ?? null}
        index={cursor.loupe}
        onnavigate={(i) => {
          cursor.loupe = i;
          selection.click(i);
        }}
        onclose={() => (cursor.loupe = null)}
        onperson={(id) => {
          filters.person = id;
          cursor.loupe = null;
        }}
        onflag={(flag) => {
          const photos = cursor.targets();
          decide(() => culling.flag(photos, flag), cursor.autoAdvance);
        }}
        onrate={(rating) => {
          const photos = cursor.targets();
          decide(() => culling.rate(photos, rating), cursor.autoAdvance);
        }}
        bind:autoAdvance={cursor.autoAdvance}
      />
    {/if}
  {/if}
</section>

<style>
  .library {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 1.2rem;
  }

  .filters {
    width: 15rem;
    flex-shrink: 0;
    overflow-y: auto;
    padding-right: 0.2rem;
  }

  .grid {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .no-match {
    margin-top: 3rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.6rem;
  }
</style>
