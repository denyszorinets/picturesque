<script lang="ts">
  import { t } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import type { PhotoSummary } from "../api";

  type Flag = "pick" | "reject" | "unflagged";

  /** The loupe's decision bar: pick, reject, unflag, stars, auto-advance. */
  interface Props {
    photo: PhotoSummary;
    onflag?: (flag: Flag) => void;
    onrate?: (rating: number) => void;
    /** Move to the next photo after every decision. */
    autoAdvance?: boolean;
  }

  let {
    photo,
    onflag,
    onrate,
    autoAdvance = $bindable(false),
  }: Props = $props();

  /** Runs an action and gives the keyboard back to the shortcuts. */
  function act(e: Event, action: () => void) {
    (e.currentTarget as HTMLElement).blur();
    action();
  }
</script>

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
    data-testid="loupe-pick"><Icon name="check" /> {t("loupe.pick")}</button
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
        onclick={(e) => act(e, () => onrate?.(photo.rating === n ? 0 : n))}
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
</style>
