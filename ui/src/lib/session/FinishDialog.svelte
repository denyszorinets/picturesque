<script lang="ts">
  import { T, t } from "../i18n";
  import * as api from "../api";
  import type { ColorLabel, FinishResult, FinishStatus } from "../api";

  interface Props {
    /** The auto-pick label from the settings; `null` writes none. */
    autoLabel: ColorLabel | null;
    onclose: () => void;
    /** Next steps after finishing. */
    onexport?: () => void;
    onnextfolder?: () => void;
  }

  let { autoLabel, onclose, onexport, onnextfolder }: Props = $props();

  let status = $state<FinishStatus | null>(null);
  let result = $state<FinishResult | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    api
      .finishStatus()
      .then((s) => (status = s))
      .catch((e: unknown) => (error = api.ApiError.from(e).message));
  });

  async function finish() {
    busy = true;
    error = null;
    try {
      result = await api.finishFolder();
    } catch (e) {
      error = api.ApiError.from(e).message;
    } finally {
      busy = false;
    }
  }

  /** A colour's name within a sentence (lower case in English). */
  const colour = (label: ColorLabel) => t(`colour.${label}`);

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && !busy) {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop" role="presentation">
  <div
    class="dialog card"
    role="dialog"
    aria-modal="true"
    aria-label={t("finish.title")}
    data-testid="finish-dialog"
  >
    <h2>{t("finish.title")}</h2>
    {#if result}
      <p data-testid="finish-result">
        {#if result.failed > 0}
          <span class="error-text"
            >{t("finish.failed", {
              sidecars: t("count.sidecars", { count: result.failed }),
              error: result.error ?? "",
            })}</span
          >
        {:else}
          {autoLabel && result.auto_labeled > 0
            ? t("finish.doneLabelled", {
                count: result.auto_labeled,
                label: colour(autoLabel),
              })
            : t("finish.done")}
        {/if}
      </p>
      <p class="muted">{t("finish.next")}</p>
      <div class="next">
        {#if onexport}
          <button
            onclick={() => {
              onclose();
              onexport?.();
            }}
            data-testid="finish-export">{t("finish.export")}</button
          >
        {/if}
        {#if onnextfolder}
          <button
            onclick={() => {
              onclose();
              onnextfolder?.();
            }}
            data-testid="finish-next-folder">{t("finish.nextFolder")}</button
          >
        {/if}
        <button class="primary" onclick={onclose}>{t("common.done")}</button>
      </div>
      {#if status && status.rejects > 0}
        <p class="muted small">
          <T
            key="finish.rejectsStay"
            params={{
              photos: t("count.rejectedPhotos", { count: status.rejects }),
            }}
          />
        </p>
      {/if}
    {:else if status}
      <ul data-testid="finish-summary">
        <li>
          {t("finish.decisions", {
            picks: t("count.picks", { count: status.picks }),
            rejects: t("count.rejects", { count: status.rejects }),
          })}
        </li>
        <li>
          {t("count.autoPicked", { count: status.auto_picked })}
          {#if autoLabel && status.auto_picked > 0}
            <T key="finish.label" params={{ label: colour(autoLabel) }} />
          {:else if !autoLabel}
            {t("finish.noLabel")}
          {/if}
        </li>
        <li>{t("finish.written")}</li>
      </ul>
      <div class="next">
        <button onclick={onclose} disabled={busy}>{t("common.cancel")}</button>
        <button
          class="primary"
          onclick={() => void finish()}
          disabled={busy}
          data-testid="finish-go"
          >{busy ? t("finish.finishing") : t("finish.go")}</button
        >
      </div>
    {:else if !error}
      <p class="muted">{t("common.loading")}</p>
    {/if}
    {#if error}<p class="error-text" role="alert">{error}</p>{/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: grid;
    place-items: center;
    background: var(--scrim);
  }

  .dialog {
    width: min(32rem, calc(100vw - 2rem));
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
    background: var(--bg);
  }

  h2 {
    font-size: 1.1rem;
  }

  ul {
    margin: 0;
    padding-left: 1.1rem;
  }

  li + li {
    margin-top: 0.3rem;
  }

  .next {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
  }

  .small {
    font-size: 0.85rem;
  }
</style>
