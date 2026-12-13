<script lang="ts">
  import { t } from "../i18n";
  import * as api from "../api";
  import Icon from "../components/Icon.svelte";
  import { waitingNote } from "../analysis/models";
  import type { AnalysisProgress } from "./analysis.svelte";
  import type { Culling } from "./culling.svelte";
  import type { SeriesActions } from "./series-actions.svelte";
  import type { SidecarProgress } from "./sidecars.svelte";

  /** The right end of the library bar: sidecars, AI warnings, the last
   * series action's outcome, culling errors, and undo/redo. */
  interface Props {
    sidecars: SidecarProgress;
    analysis: AnalysisProgress;
    series: SeriesActions;
    culling: Culling;
    /** Opens Settings (to download AI models). */
    onsettings?: () => void;
  }

  let { sidecars, analysis, series, culling, onsettings }: Props = $props();
</script>

<!-- Status and history stay together at the right, even when the bar wraps. -->
<div class="trailing">
  {#if sidecars.label}
    {@const folder = sidecars.status?.folder}
    {#if api.canReveal() && folder}
      <button
        class="link sidecars {sidecars.label.tone}"
        onclick={() => void api.revealInFolder(folder)}
        title={t("library.sidecarsRevealTitle", {
          status: sidecars.label.title,
        })}
        data-testid="sidecar-status">{sidecars.label.text}</button
      >
    {:else}
      <span
        class="sidecars {sidecars.label.tone}"
        title={sidecars.label.title}
        data-testid="sidecar-status">{sidecars.label.text}</span
      >
    {/if}
  {/if}
  {#if analysis.status?.ai_unavailable}
    <!-- #154: the AI runtime cannot run on this processor. -->
    <button
      class="link warn"
      onclick={() => onsettings?.()}
      title={analysis.status.ai_unavailable}
      data-testid="analysis-ai-unavailable"
      ><Icon name="exclamation-triangle" />
      {t("library.aiUnavailable")}</button
    >
  {:else if analysis.status && analysis.status.waiting_for_models.length > 0}
    <button
      class="link warn"
      onclick={() => onsettings?.()}
      title={waitingNote(analysis.status.waiting_for_models)}
      data-testid="analysis-needs-models"
      ><Icon name="exclamation-triangle" />
      {t("library.needsModels")}</button
    >
  {/if}
  {#if series.error}
    <span class="error-text" role="alert">{series.error}</span>
  {/if}
  {#if series.note}
    <span class="note" role="status" data-testid="series-note"
      >{series.note}</span
    >
  {/if}
  {#if culling.error}
    <span class="error-text" role="alert">{culling.error}</span>
  {/if}
  <div class="group history" role="group" aria-label={t("library.history")}>
    <button
      class="small"
      onclick={() => culling.undo()}
      disabled={!culling.canUndo}
      title={t("library.undoTitle")}
      aria-label={t("library.undo")}><Icon name="arrow-uturn-left" /></button
    >
    <button
      class="small"
      onclick={() => culling.redo()}
      disabled={!culling.canRedo}
      title={t("library.redoTitle")}
      aria-label={t("library.redo")}><Icon name="arrow-uturn-right" /></button
    >
  </div>
</div>

<style>
  .group {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .small {
    height: 2rem;
    padding: 0.2rem 0.7rem;
    font-size: 0.85rem;
  }

  .trailing {
    margin-left: auto;
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: 0.5rem 0.75rem;
  }

  /* Undo and Redo read as one control. */
  .history {
    gap: 0;
  }

  .history > :first-child {
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }

  .history > :last-child {
    margin-left: -1px;
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
  }

  .history .small {
    padding: 0.2rem 0.55rem;
  }

  .sidecars {
    font-size: 0.85rem;
    white-space: nowrap;
  }

  .sidecars.ok {
    color: var(--accent);
  }

  .sidecars.busy {
    color: var(--muted);
  }

  .sidecars.error {
    color: var(--danger);
    font-weight: 600;
  }

  .note {
    color: var(--muted);
  }

  .link {
    border: none;
    background: none;
    padding: 0.1rem 0.35rem;
    color: var(--muted);
    font-size: 0.82rem;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .link:hover {
    background: none;
    color: var(--fg);
  }

  /* After :hover, so warnings keep their colour. */
  .link.warn {
    color: var(--warn);
  }
</style>
