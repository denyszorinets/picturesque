<script lang="ts">
  import { t } from "../i18n";
  import LoupeCull from "./LoupeCull.svelte";
  import LoupeInfo from "./LoupeInfo.svelte";
  import LoupeToolbar from "./LoupeToolbar.svelte";
  import { LoupeZoom } from "./loupe-zoom.svelte";
  import SeriesRibbon from "./SeriesRibbon.svelte";
  import { SeriesStrip, stripPrefs } from "./series-strip.svelte";
  import {
    ApiError,
    criticStatus,
    getPhoto,
    type CriticStatus,
    type PairView,
    type PhotoDetail,
  } from "../api";
  import { isPair, pairSetting, photoUrl, viewLabel } from "./pair-view.svelte";
  import type { LibraryStore } from "./store.svelte";

  type Flag = "pick" | "reject" | "unflagged";

  interface Props {
    store: LibraryStore;
    /** Index of the shown photo in the timeline list. */
    index: number;
    onnavigate: (index: number) => void;
    onclose: () => void;
    /** Flags or rates the shown photo (the same as the P/X/U and 0–5 keys). */
    onflag?: (flag: Flag) => void;
    onrate?: (rating: number) => void;
    /** Move to the next photo after every decision. */
    autoAdvance?: boolean;
    /** The library folder, to show files in the file manager. */
    libraryFolder?: string | null;
    /** Shows only the photos of a person (a face in the info panel). */
    onperson?: (personId: number) => void;
  }

  let {
    store,
    index,
    onnavigate,
    onclose,
    onflag,
    onrate,
    autoAdvance = $bindable(false),
    libraryFolder = null,
    onperson,
  }: Props = $props();

  const zoom = new LoupeZoom();
  let showInfo = $state(true);

  const photo = $derived(store.photos[index]);

  /** Whether critiques are on; checked once per loupe. */
  let critic = $state<CriticStatus | null>(null);
  $effect(() => {
    criticStatus()
      .then((s) => (critic = s))
      .catch(() => {});
  });

  // Details for the info panel, loaded even while it is hidden.
  let detail = $state<PhotoDetail | null>(null);
  let detailError = $state<string | null>(null);
  $effect(() => {
    const id = photo?.id;
    detail = null;
    detailError = null;
    if (id === undefined) return;
    getPhoto(id)
      .then((d) => {
        if (photo?.id === id) detail = d;
      })
      .catch((e: unknown) => (detailError = ApiError.from(e).message));
  });

  // The photo's series: the ribbon, and what to compare with.
  const strip = new SeriesStrip();
  $effect(() => {
    // Decisions change what the ribbon shows (rejects, picks, the best).
    void [photo?.id, photo?.flag, photo?.best_in_series, photo?.series_id];
    void strip.load(photo);
  });
  const inSeries = $derived(!!photo && strip.position(photo.id) !== null);
  const rival = $derived(
    inSeries && stripPrefs.compareBest && photo ? strip.rival(photo.id) : null,
  );
  const inList = (id: number) => store.photos.some((p) => p.id === id);
  function openFromRibbon(id: number) {
    const at = store.photos.findIndex((p) => p.id === id);
    if (at >= 0) onnavigate(at);
  }
  function toggleCompare() {
    if (inSeries) stripPrefs.compareBest = !stripPrefs.compareBest;
  }
  /** The file of a RAW+JPEG pair shown; kept while moving through photos. */
  let view = $derived<PairView>(pairSetting.view);
  /** The shown file could not be rendered. */
  let broken = $state(false);

  $effect(() => {
    void store.ensureLoaded(Math.min(store.total - 1, index + 1));
  });

  // A new photo starts fitted.
  $effect(() => {
    void index;
    zoom.reset();
  });

  $effect(() => {
    void [index, view];
    broken = false;
  });

  // Preload neighbours so moving through photos feels instant.
  $effect(() => {
    for (const i of [index - 1, index + 1]) {
      const neighbour = store.photos[i];
      if (neighbour) new Image().src = photoUrl(neighbour, "preview", view);
    }
  });

  function go(delta: number) {
    const next = index + delta;
    if (next >= 0 && next < store.total) onnavigate(next);
  }

  /** Shows the other file of a pair; while zoomed, the same spot stays in view. */
  function toggleView() {
    if (!photo || !isPair(photo)) return;
    zoom.keepSpot();
    view = view === "raw" ? "image" : "raw";
  }

  function onFullLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    zoom.loaded(img.naturalWidth, img.naturalHeight);
  }

  function onpointerdown(e: PointerEvent) {
    if (zoom.pointerDown(e.clientX, e.clientY))
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const actions: Record<string, () => void> = {
      ArrowRight: () => go(1),
      ArrowLeft: () => go(-1),
      Escape: () => (zoom.zoomed ? (zoom.zoomed = false) : onclose()),
      z: () => zoom.toggle(),
      Z: () => zoom.toggle(),
      i: () => (showInfo = !showInfo),
      I: () => (showInfo = !showInfo),
      r: toggleView,
      R: toggleView,
      v: toggleCompare,
      V: toggleCompare,
    };
    const action = actions[e.key];
    if (action) {
      e.preventDefault();
      e.stopPropagation();
      action();
    }
  }
</script>

<svelte:window {onkeydown} />

<div
  class="loupe"
  role="dialog"
  aria-modal="true"
  aria-label={t("loupe.label")}
  data-testid="loupe"
>
  <div
    class="stage"
    class:has-ribbon={inSeries}
    class:versus={!!rival && !zoom.zoomed}
  >
    {#if photo}
      <!-- A new element per photo: a reused <img> keeps showing the previous
           photo until the next one has loaded. -->
      {#key photo.id}
        {#if zoom.zoomed}
          <div
            class="scroller"
            bind:this={zoom.scroller}
            role="presentation"
            {onpointerdown}
            onpointermove={(e) => zoom.pointerMove(e.clientX, e.clientY)}
            onpointerup={(e) => zoom.pointerUp(e.clientX, e.clientY)}
            data-testid="loupe-zoomed"
          >
            {#if !zoom.fullLoaded}<p class="loading">
                {t("compare.loadingFull")}
              </p>{/if}
            <img
              class="full"
              class:hidden={!zoom.fullLoaded}
              src={photoUrl(photo, "full", view)}
              alt={photo.file_name}
              draggable="false"
              onload={onFullLoad}
            />
          </div>
        {:else}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
          <img
            class="fitted"
            class:gone={broken}
            src={photoUrl(photo, "preview", view)}
            alt={photo.file_name}
            draggable="false"
            onclick={(e) =>
              zoom.clickAt(
                e.currentTarget.getBoundingClientRect(),
                e.clientX,
                e.clientY,
              )}
            onerror={() => (broken = true)}
            data-testid="loupe-image"
          />
          {#if broken}
            <p class="loading" data-testid="loupe-broken">
              {isPair(photo)
                ? t("loupe.cantShowPair", {
                    file: viewLabel(photo, view),
                    other: viewLabel(photo, view === "raw" ? "image" : "raw"),
                  })
                : t("loupe.cantShow", { file: viewLabel(photo, view) })}
            </p>
          {/if}
        {/if}
      {/key}
    {:else}
      <p class="loading">{t("common.loading")}</p>
    {/if}

    {#if rival && !zoom.zoomed}
      <figure class="rival" data-testid="loupe-rival">
        {#key rival.photo.id}
          <img
            class="fitted"
            src={photoUrl(rival.photo, "preview", view)}
            alt={rival.photo.file_name}
            draggable="false"
            data-testid="loupe-rival-image"
          />
        {/key}
        <figcaption data-testid="loupe-rival-label">
          {t(rival.runnerUp ? "loupe.runnerUp" : "loupe.bestOfSeries", {
            file: rival.photo.file_name,
          })}
        </figcaption>
      </figure>
    {/if}

    {#if inSeries && photo}
      <SeriesRibbon
        members={strip.members}
        currentId={photo.id}
        bestId={strip.bestId}
        reachable={inList}
        onselect={openFromRibbon}
      />
    {/if}

    <LoupeToolbar
      {photo}
      {index}
      total={store.total}
      {zoom}
      {view}
      {inSeries}
      bind:showInfo
      ongo={go}
      ontoggleview={toggleView}
      ontogglecompare={toggleCompare}
      {onclose}
    />

    {#if photo}
      <LoupeCull {photo} {onflag} {onrate} bind:autoAdvance />
    {/if}
  </div>

  {#if showInfo}
    <LoupeInfo
      {photo}
      {detail}
      {detailError}
      {critic}
      {libraryFolder}
      {onperson}
    />
  {/if}
</div>

<style>
  .loupe {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: flex;
    background: #0d0d0c;
    color: #ececea;
  }

  .stage {
    --ribbon-height: 0px;
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .stage.has-ribbon {
    --ribbon-height: 5.5rem;
  }

  .fitted {
    max-width: calc(100% - 2rem);
    max-height: calc(100% - 5rem - var(--ribbon-height));
    object-fit: contain;
    cursor: zoom-in;
    user-select: none;
  }

  /* Side by side: two equal columns between the toolbars and the ribbon. */
  .stage.versus {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    gap: 1rem;
    place-items: center;
    padding: 4.5rem 1rem calc(4.5rem + var(--ribbon-height));
    box-sizing: border-box;
  }

  .versus .fitted {
    max-width: 100%;
    max-height: 100%;
  }

  .rival {
    margin: 0;
    height: 100%;
    max-width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    min-width: 0;
  }

  .versus .rival .fitted {
    max-height: calc(100% - 1.6rem);
    cursor: default;
  }

  .rival figcaption {
    color: #9a9a94;
    font-size: 0.8rem;
  }

  .scroller {
    position: absolute;
    inset: 0;
    overflow: auto;
    cursor: grab;
    display: grid;
    place-items: center;
  }

  .scroller:active {
    cursor: grabbing;
  }

  .full {
    max-width: none;
    user-select: none;
  }

  .fitted.gone {
    display: none;
  }

  .full.hidden {
    visibility: hidden;
    position: absolute;
  }

  .loading {
    color: #9a9a94;
  }
</style>
