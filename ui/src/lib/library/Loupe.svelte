<script lang="ts">
  import { t, type MessageKey } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import Critique from "./Critique.svelte";
  import SeriesRibbon from "./SeriesRibbon.svelte";
  import { seriesLabel } from "./series-label";
  import { SeriesStrip, stripPrefs } from "./series-strip.svelte";
  import {
    ApiError,
    canReveal,
    criticStatus,
    critiquePhoto,
    getCritique,
    getPhoto,
    type CriticStatus,
    revealInFolder,
    type PairView,
    type PhotoDetail,
  } from "../api";
  import { isPair, pairSetting, photoUrl, viewLabel } from "./pair-view.svelte";
  import { joinPath } from "./sidecars.svelte";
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
  }: Props = $props();

  /** Runs a toolbar action and gives the keyboard back to the shortcuts. */
  function act(e: Event, action: () => void) {
    (e.currentTarget as HTMLElement).blur();
    action();
  }

  let zoomed = $state(false);
  let showInfo = $state(true);
  let detail = $state<PhotoDetail | null>(null);
  let detailError = $state<string | null>(null);
  let fullLoaded = $state(false);
  let scroller: HTMLDivElement | undefined = $state();
  /** Where in the photo (0–1) to centre when zooming in. */
  let focusPoint = { x: 0.5, y: 0.5 };
  let drag: { x: number; y: number; left: number; top: number } | null = null;

  const photo = $derived(store.photos[index]);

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
  /** Whether critiques are on; checked once per loupe. */
  let critic = $state<CriticStatus | null>(null);
  $effect(() => {
    criticStatus()
      .then((s) => (critic = s))
      .catch(() => {});
  });
  const PAIR_BUTTONS: [PairView, MessageKey & `loupe.show${string}`][] = [
    ["image", "loupe.showImage"],
    ["raw", "loupe.showRaw"],
  ];
  /** The file of a RAW+JPEG pair shown; kept while moving through photos. */
  let view = $derived<PairView>(pairSetting.view);
  /** The shown file could not be rendered. */
  let broken = $state(false);

  $effect(() => {
    void store.ensureLoaded(Math.min(store.total - 1, index + 1));
  });

  // Details for the info panel.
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

  // A new photo starts fitted.
  $effect(() => {
    void index;
    zoomed = false;
    fullLoaded = false;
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

  const percent = (score: number) => `${Math.round(score * 100)}%`;

  function go(delta: number) {
    const next = index + delta;
    if (next >= 0 && next < store.total) onnavigate(next);
  }

  function toggleZoom(point?: { x: number; y: number }) {
    focusPoint = point ?? { x: 0.5, y: 0.5 };
    zoomed = !zoomed;
  }

  /** Shows the other file of a pair; while zoomed, the same spot stays in view. */
  function toggleView() {
    if (!photo || !isPair(photo)) return;
    if (zoomed && fullLoaded && scroller && scroller.scrollWidth > 0) {
      focusPoint = {
        x:
          (scroller.scrollLeft + scroller.clientWidth / 2) /
          scroller.scrollWidth,
        y:
          (scroller.scrollTop + scroller.clientHeight / 2) /
          scroller.scrollHeight,
      };
    }
    view = view === "raw" ? "image" : "raw";
  }

  function onFullLoad(e: Event) {
    fullLoaded = true;
    const img = e.currentTarget as HTMLImageElement;
    if (!scroller) return;
    scroller.scrollLeft =
      img.naturalWidth * focusPoint.x - scroller.clientWidth / 2;
    scroller.scrollTop =
      img.naturalHeight * focusPoint.y - scroller.clientHeight / 2;
  }

  function clickFitted(e: MouseEvent) {
    const img = e.currentTarget as HTMLImageElement;
    const rect = img.getBoundingClientRect();
    toggleZoom({
      x: (e.clientX - rect.left) / rect.width,
      y: (e.clientY - rect.top) / rect.height,
    });
  }

  function onpointerdown(e: PointerEvent) {
    if (!scroller) return;
    drag = {
      x: e.clientX,
      y: e.clientY,
      left: scroller.scrollLeft,
      top: scroller.scrollTop,
    };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function onpointermove(e: PointerEvent) {
    if (!drag || !scroller) return;
    scroller.scrollLeft = drag.left - (e.clientX - drag.x);
    scroller.scrollTop = drag.top - (e.clientY - drag.y);
  }

  function onpointerup(e: PointerEvent) {
    const moved =
      drag && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) > 4;
    drag = null;
    if (!moved) zoomed = false;
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const actions: Record<string, () => void> = {
      ArrowRight: () => go(1),
      ArrowLeft: () => go(-1),
      Escape: () => (zoomed ? (zoomed = false) : onclose()),
      z: () => toggleZoom(),
      Z: () => toggleZoom(),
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

  function bytes(n: number): string {
    return n >= 1e6
      ? `${(n / 1e6).toFixed(1)} MB`
      : `${Math.max(1, Math.round(n / 1e3))} KB`;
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
    class:versus={!!rival && !zoomed}
  >
    {#if photo}
      <!-- A new element per photo: a reused <img> keeps showing the previous
           photo until the next one has loaded. -->
      {#key photo.id}
        {#if zoomed}
          <div
            class="scroller"
            bind:this={scroller}
            role="presentation"
            {onpointerdown}
            {onpointermove}
            {onpointerup}
            data-testid="loupe-zoomed"
          >
            {#if !fullLoaded}<p class="loading">
                {t("compare.loadingFull")}
              </p>{/if}
            <img
              class="full"
              class:hidden={!fullLoaded}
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
            onclick={clickFitted}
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

    {#if rival && !zoomed}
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

    <div class="toolbar">
      <button
        onclick={() => go(-1)}
        disabled={index === 0}
        aria-label={t("compare.previous")}><Icon name="chevron-left" /></button
      >
      <span data-testid="loupe-position">{index + 1} / {store.total}</span>
      <button
        onclick={() => go(1)}
        disabled={index >= store.total - 1}
        aria-label={t("compare.next")}><Icon name="chevron-right" /></button
      >
      <button onclick={() => toggleZoom()} aria-pressed={zoomed}
        ><Icon name="magnifying-glass-plus" />
        {zoomed ? t("compare.fit") : t("compare.full")}</button
      >
      <button onclick={() => (showInfo = !showInfo)} aria-pressed={showInfo}
        ><Icon name="information-circle" /> {t("loupe.info")}</button
      >
      {#if inSeries}
        <button
          onclick={(e) => act(e, toggleCompare)}
          aria-pressed={stripPrefs.compareBest}
          title={t("loupe.compareTitle")}
          data-testid="loupe-compare-best"
          ><Icon name="squares-2x2" /> {t("loupe.compare")}</button
        >
      {/if}
      {#if photo && isPair(photo)}
        <span
          class="pair"
          role="group"
          aria-label={t("loupe.fileShown")}
          data-testid="loupe-pair"
        >
          {#each PAIR_BUTTONS as [v, title] (v)}
            <button
              aria-pressed={view === v}
              title={t(title)}
              onclick={(e) => act(e, () => view !== v && toggleView())}
              data-testid={`loupe-show-${v}`}>{viewLabel(photo, v)}</button
            >
          {/each}
        </span>
      {:else if photo}
        <span
          class="format"
          title={t("loupe.onlyFile")}
          data-testid="loupe-format">{viewLabel(photo, view)}</span
        >
      {/if}
      <button onclick={onclose} aria-label={t("common.close")}
        ><Icon name="x-mark" /></button
      >
    </div>

    {#if photo}
      <div class="toolbar cull" role="group" aria-label={t("loupe.decision")}>
        {#if photo.keeper && photo.flag === "unflagged"}
          <span
            class="auto"
            title={t("loupe.autoTitle")}
            data-testid="loupe-auto-picked">{t("loupe.auto")}</span
          >
        {/if}
        {#if photo.suggested_reject && photo.flag === "unflagged"}
          <span
            class="auto"
            title={t("loupe.suggestTitle")}
            data-testid="loupe-suggested-reject"
            >{t("loupe.suggest", {
              reason: t(`reject.${photo.suggested_reject}`),
            })}</span
          >
        {/if}
        <button
          class="pick"
          aria-pressed={photo.flag === "pick"}
          title={t("loupe.pickTitle")}
          onclick={(e) => act(e, () => onflag?.("pick"))}
          data-testid="loupe-pick"
          ><Icon name="check" /> {t("loupe.pick")}</button
        >
        <button
          class="reject"
          aria-pressed={photo.flag === "reject"}
          title={t("loupe.rejectTitle")}
          onclick={(e) => act(e, () => onflag?.("reject"))}
          data-testid="loupe-reject"
          ><Icon name="x-mark" /> {t("loupe.reject")}</button
        >
        <button
          title={t("loupe.unflagTitle")}
          disabled={photo.flag === "unflagged"}
          onclick={(e) => act(e, () => onflag?.("unflagged"))}
          data-testid="loupe-unflag">{t("loupe.unflag")}</button
        >
        <span class="stars" data-testid="loupe-stars">
          {#each [1, 2, 3, 4, 5] as n (n)}
            <button
              class="star"
              class:on={photo.rating >= n}
              aria-label={t("count.stars", { count: n })}
              aria-pressed={photo.rating === n}
              title={photo.rating === n
                ? t("loupe.clearRating")
                : t("loupe.starTitle", { count: n })}
              onclick={(e) =>
                act(e, () => onrate?.(photo.rating === n ? 0 : n))}
              ><Icon name="star" /></button
            >
          {/each}
        </span>
        <label class="advance" title={t("loupe.advanceTitle")}>
          <input
            type="checkbox"
            bind:checked={autoAdvance}
            onchange={(e) => e.currentTarget.blur()}
            data-testid="loupe-auto-advance"
          />
          {t("loupe.advance")}
        </label>
      </div>
    {/if}
  </div>

  {#if showInfo}
    <aside class="info" data-testid="loupe-info">
      {#if detail}
        <h2>{photo?.file_name}</h2>
        <dl>
          {#if detail.captured_at}
            <dt>{t("loupe.taken")}</dt>
            <dd>
              {detail.captured_at.replace("T", " ")}{detail.utc_offset
                ? ` (UTC${detail.utc_offset})`
                : ""}
            </dd>
          {/if}
          {#if detail.camera}<dt>{t("loupe.camera")}</dt>
            <dd>{detail.camera}</dd>{/if}
          {#if detail.lens}<dt>{t("loupe.lens")}</dt>
            <dd>{detail.lens}</dd>{/if}
          {#if detail.aperture || detail.shutter || detail.iso || detail.focal_length}
            <dt>{t("loupe.exposure")}</dt>
            <dd data-testid="loupe-exposure">
              {[
                detail.aperture,
                detail.shutter,
                detail.iso ? t("loupe.iso", { iso: String(detail.iso) }) : null,
                detail.focal_length,
              ]
                .filter(Boolean)
                .join(" · ")}
            </dd>
          {/if}
          {#if photo && seriesLabel(photo, true)}
            {@const label = seriesLabel(photo, true)}
            <dt>{t("loupe.series")}</dt>
            <dd data-testid="loupe-series-position">
              {[label?.head, label?.tag].filter(Boolean).join(" · ")}
            </dd>
          {/if}
          {#if detail.score !== null}
            <dt>{t("loupe.score")}</dt>
            <dd data-testid="loupe-score" title={t("loupe.scoreTitle")}>
              {percent(detail.score)}
            </dd>
          {/if}
          {#if detail.quality}
            <dt>{t("loupe.quality")}</dt>
            <dd data-testid="loupe-quality" title={t("loupe.qualityTitle")}>
              {t("loupe.qualityValue", {
                sharpness: percent(detail.quality.sharpness),
                exposure: percent(detail.quality.exposure),
                noise: percent(detail.quality.noise),
              })}
            </dd>
          {/if}
          {#if detail.aesthetic}
            <dt>{t("loupe.aesthetic")}</dt>
            <dd
              data-testid="loupe-aesthetic"
              title={t("loupe.aestheticTitle", {
                rating: detail.aesthetic.rating.toFixed(1),
              })}
            >
              {percent(detail.aesthetic.score)}
            </dd>
          {/if}
          {#if detail.critique_score !== null}
            <dt>{t("loupe.critic")}</dt>
            <dd data-testid="loupe-critic" title={t("loupe.criticTitle")}>
              {percent(detail.critique_score)}
            </dd>
          {/if}
          {#if detail.taste !== null}
            <dt>{t("loupe.taste")}</dt>
            <dd data-testid="loupe-taste" title={t("loupe.tasteTitle")}>
              {percent(detail.taste)}
            </dd>
          {/if}
          {#if detail.faces && detail.faces.length > 0}
            {@const closed = detail.faces.filter((f) => f.eyes_closed).length}
            <dt>{t("loupe.faces")}</dt>
            <dd data-testid="loupe-faces">
              {t(closed > 0 ? "loupe.facesClosed" : "loupe.facesValue", {
                faces: t("count.faces", { count: detail.faces.length }),
                closed,
                sharpest: percent(
                  Math.max(...detail.faces.map((f) => f.sharpness)),
                ),
              })}
            </dd>
          {/if}
          {#if detail.width && detail.height}<dt>{t("loupe.size")}</dt>
            <dd>{detail.width} × {detail.height}</dd>{/if}
          {#if detail.place}<dt>{t("loupe.place")}</dt>
            <dd>{detail.place}</dd>{/if}
          {#if detail.latitude !== null && detail.longitude !== null}
            <dt>{t("loupe.gps")}</dt>
            <dd>{detail.latitude.toFixed(5)}, {detail.longitude.toFixed(5)}</dd>
          {/if}
          <dt>{t("loupe.files")}</dt>
          <dd>
            {#each detail.files as file (file.path)}
              <div class="file">
                <code>{file.path}</code>
                <span class="muted">{bytes(file.size)}</span>
                {#if libraryFolder && canReveal()}
                  {@const folder = libraryFolder}
                  <button
                    class="link"
                    onclick={() =>
                      void revealInFolder(joinPath(folder, file.path))}
                    title={t("loupe.revealTitle")}
                    data-testid="reveal-file">{t("loupe.reveal")}</button
                  >
                {/if}
              </div>
            {/each}
          </dd>
        </dl>
      {:else if detailError}
        <p class="error-text">{detailError}</p>
      {/if}
      {#if detail && detail.reasons.length > 0}
        <h3 class="why">{t("loupe.why")}</h3>
        <ul class="reasons" data-testid="loupe-reasons">
          {#each detail.reasons as reason (reason.text)}
            <li class={reason.tone}>
              <span class="mark" aria-hidden="true"
                >{#if reason.tone === "good"}<Icon
                    name="check"
                  />{:else if reason.tone === "bad"}<Icon
                    name="x-mark"
                  />{:else}•{/if}</span
              >{reason.text}
            </li>
          {/each}
        </ul>
      {/if}
      {#if photo}
        <Critique
          photoId={photo.id}
          status={critic}
          load={getCritique}
          run={critiquePhoto}
        />
      {/if}
      <p class="keys muted">
        {photo && isPair(photo) ? t("loupe.keysPair") : t("loupe.keys")}
      </p>
    </aside>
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

  .toolbar {
    position: absolute;
    bottom: calc(1rem + var(--ribbon-height));
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.35rem 0.5rem;
    width: max-content;
    max-width: calc(100% - 2rem);
    white-space: nowrap;
    background: rgb(30 30 28 / 0.85);
    border-radius: 10px;
    font-size: 0.85rem;
  }

  .toolbar button {
    background: transparent;
    color: inherit;
    border-color: #3a3a36;
    padding: 0.25rem 0.6rem;
  }

  .toolbar button[aria-pressed="true"] {
    background: #3a3a36;
  }

  .pair {
    display: flex;
  }

  .pair button {
    font-size: 0.8rem;
    font-weight: 700;
  }

  .pair button:first-child {
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }

  .pair button:last-child {
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
    border-left: none;
  }

  .format {
    font-size: 0.8rem;
    font-weight: 700;
    color: #b5b5ae;
    padding: 0 0.3rem;
  }

  .toolbar.cull {
    top: 1rem;
    bottom: auto;
  }

  .cull .pick[aria-pressed="true"] {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-fg);
  }

  .cull .reject[aria-pressed="true"] {
    background: var(--danger);
    border-color: var(--danger);
    color: #fff;
  }

  .cull .auto {
    color: #8ee3ad;
    border: 1.5px solid #8ee3ad;
    border-radius: 6px;
    padding: 0.15rem 0.45rem;
    font-size: 0.8rem;
    white-space: nowrap;
  }

  .cull .stars {
    display: flex;
  }

  .cull .star {
    border: none;
    padding: 0.2rem 0.2rem;
    color: #6b6b66;
    --icon-size: 1.15rem;
  }

  .cull .star:hover:not(.on) {
    color: #9a9a94;
  }

  .cull .star.on {
    color: #f2c94c;
  }

  .cull .star[aria-pressed="true"] {
    background: transparent;
  }

  .advance {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    margin-left: 0.4rem;
    white-space: nowrap;
  }

  .info {
    width: 20rem;
    flex-shrink: 0;
    padding: 1.2rem;
    background: #171716;
    border-left: 1px solid #2a2a27;
    overflow-y: auto;
    font-size: 0.85rem;
  }

  .info h2 {
    font-size: 1rem;
    overflow-wrap: anywhere;
    margin-bottom: 0.8rem;
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.45rem 0.8rem;
    margin: 0;
  }

  dt {
    color: #9a9a94;
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .file {
    margin-bottom: 0.2rem;
  }

  .why {
    margin: 1.2rem 0 0.4rem;
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #9a9a94;
  }

  .reasons {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .reasons li {
    display: flex;
    gap: 0.5rem;
  }

  .mark {
    width: 1rem;
    flex-shrink: 0;
    display: inline-flex;
    justify-content: center;
    align-items: center;
    font-weight: 700;
    --icon-size: 0.95rem;
  }

  .reasons .good .mark {
    color: #3fb36b;
  }

  .reasons .bad .mark {
    color: #ef6a5b;
  }

  .reasons .info .mark {
    color: #9a9a94;
  }

  .keys {
    margin-top: 1.5rem;
    font-size: 0.8rem;
  }

  @media (max-width: 900px) {
    .info {
      display: none;
    }
  }
</style>
