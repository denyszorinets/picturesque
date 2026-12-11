<script lang="ts">
  import { t, type MessageKey } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import type { PairView, PhotoSummary } from "../api";
  import { isPair, viewLabel } from "./pair-view.svelte";
  import { stripPrefs } from "./series-strip.svelte";
  import type { LoupeZoom } from "./loupe-zoom.svelte";

  /** The loupe's top bar: position, zoom, info, compare, pair file, close. */
  interface Props {
    photo: PhotoSummary | undefined;
    index: number;
    total: number;
    zoom: LoupeZoom;
    /** The file of a RAW+JPEG pair shown. */
    view: PairView;
    inSeries: boolean;
    showInfo: boolean;
    /** Moves by `delta` photos. */
    ongo: (delta: number) => void;
    ontoggleview: () => void;
    ontogglecompare: () => void;
    onclose: () => void;
  }

  let {
    photo,
    index,
    total,
    zoom,
    view,
    inSeries,
    showInfo = $bindable(),
    ongo,
    ontoggleview,
    ontogglecompare,
    onclose,
  }: Props = $props();

  const PAIR_BUTTONS: [PairView, MessageKey & `loupe.show${string}`][] = [
    ["image", "loupe.showImage"],
    ["raw", "loupe.showRaw"],
  ];

  /** Runs a toolbar action and gives the keyboard back to the shortcuts. */
  function act(e: Event, action: () => void) {
    (e.currentTarget as HTMLElement).blur();
    action();
  }
</script>

<div class="toolbar">
  <button
    onclick={() => ongo(-1)}
    disabled={index === 0}
    aria-label={t("compare.previous")}><Icon name="chevron-left" /></button
  >
  <span data-testid="loupe-position">{index + 1} / {total}</span>
  <button
    onclick={() => ongo(1)}
    disabled={index >= total - 1}
    aria-label={t("compare.next")}><Icon name="chevron-right" /></button
  >
  <button onclick={() => zoom.toggle()} aria-pressed={zoom.zoomed}
    ><Icon name="magnifying-glass-plus" />
    {zoom.zoomed ? t("compare.fit") : t("compare.full")}</button
  >
  <button onclick={() => (showInfo = !showInfo)} aria-pressed={showInfo}
    ><Icon name="information-circle" /> {t("loupe.info")}</button
  >
  {#if inSeries}
    <button
      onclick={(e) => act(e, ontogglecompare)}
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
          onclick={(e) => act(e, () => view !== v && ontoggleview())}
          data-testid={`loupe-show-${v}`}>{viewLabel(photo, v)}</button
        >
      {/each}
    </span>
  {:else if photo}
    <span class="format" title={t("loupe.onlyFile")} data-testid="loupe-format"
      >{viewLabel(photo, view)}</span
    >
  {/if}
  <button onclick={onclose} aria-label={t("common.close")}
    ><Icon name="x-mark" /></button
  >
</div>

<style>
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
</style>
