<script lang="ts">
  import { T, t } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import * as api from "../api";
  import type { RejectMovePlan, RejectMoveResult } from "../api";
  import { formatSize } from "../ai/models.svelte";

  interface Props {
    /** Rejected photos in the library (from the facets). */
    rejected: number;
    /** Called after files moved, so the view can refresh. */
    onmoved?: () => void;
  }

  let { rejected, onmoved }: Props = $props();

  let plan = $state<RejectMovePlan | null>(null);
  let result = $state<RejectMoveResult | null>(null);
  let undone = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function run<T>(call: () => Promise<T>): Promise<T | undefined> {
    busy = true;
    error = null;
    try {
      return await call();
    } catch (e) {
      error = api.ApiError.from(e).message;
    } finally {
      busy = false;
    }
  }

  async function ask() {
    result = null;
    undone = false;
    plan = (await run(api.planRejectMove)) ?? null;
  }

  async function move() {
    const moved = await run(api.moveRejects);
    plan = null;
    if (moved) {
      result = moved;
      onmoved?.();
    }
  }

  async function undo() {
    if (result?.batch == null) return;
    const back = await run(() => api.undoRejectMove(result!.batch!));
    if (back) {
      undone = true;
      onmoved?.();
    }
  }
</script>

{#if plan}
  <span class="confirm" data-testid="rejects-confirm">
    {#if plan.photos === 0}
      {t("move.none")}
      <button class="small" onclick={() => (plan = null)}
        >{t("common.ok")}</button
      >
    {:else}
      <T
        key="move.ask"
        params={{
          photos: t("count.rejectedPhotos", { count: plan.photos }),
          files: plan.files,
          size: formatSize(plan.bytes),
        }}
      />
      <button
        class="small primary"
        onclick={move}
        disabled={busy}
        data-testid="rejects-move">{t("move.go")}</button
      >
      <button class="small" onclick={() => (plan = null)}
        >{t("common.cancel")}</button
      >
    {/if}
  </span>
{:else if result}
  <span class="confirm" data-testid="rejects-result">
    {#if undone}
      {t("move.undone", { count: result.moved })}
    {:else}
      <T
        key={result.failed.length > 0 ? "move.movedFailed" : "move.moved"}
        params={{
          photos: t("count.photos", { count: result.moved }),
          failed: result.failed.length,
        }}
      />
      {#if result.batch !== null}
        <button
          class="small"
          onclick={undo}
          disabled={busy}
          data-testid="rejects-undo">{t("common.undo")}</button
        >
      {/if}
    {/if}
    <button
      class="small link"
      onclick={() => (result = null)}
      aria-label={t("common.dismiss")}><Icon name="x-mark" /></button
    >
  </span>
{:else if rejected > 0}
  <button
    class="small"
    onclick={ask}
    disabled={busy}
    title={t("move.title")}
    data-testid="rejects-open"
    ><Icon name="archive-box" /> {t("move.open")}</button
  >
{/if}
{#if error}
  <span class="error-text" role="alert">{error}</span>
{/if}
{#if result && result.failed.length > 0 && !undone}
  <span class="error-text" title={result.failed.map((f) => f.error).join("\n")}
    >{result.failed[0]!.error}</span
  >
{/if}

<style>
  .confirm {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.2rem 0.6rem;
    border-radius: 6px;
    background: var(--surface-2);
    font-size: 0.85rem;
  }

  .small {
    padding: 0.2rem 0.6rem;
    font-size: 0.85rem;
  }

  .link {
    border: none;
    background: none;
    color: var(--muted);
  }
</style>
