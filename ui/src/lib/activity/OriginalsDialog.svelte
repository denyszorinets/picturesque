<script lang="ts">
  import { T, t } from "../i18n";
  import * as api from "../api";
  import type { OriginalsPlan, OriginalsStatus } from "../api";
  import { formatSize } from "../ai/models.svelte";

  interface Props {
    /** The folder whose originals would be deleted. */
    source: { id: number; path: string };
    onclose: () => void;
  }

  let { source, onclose }: Props = $props();

  /** How often progress is read while deleting (events may be missed). */
  const POLL_MS = 500;

  let plan = $state<OriginalsPlan | null>(null);
  let status = $state<OriginalsStatus | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const running = $derived(status?.state === "running");
  const finished = $derived(!!status && status.state !== "running");

  $effect(() => {
    api
      .originalsPlan(source.id)
      .then((p) => (plan = p))
      .catch((e: unknown) => (error = api.ApiError.from(e).message));
  });

  // Follows a run that is going, also one started before the dialog opened.
  $effect(() => {
    if (!running) return;
    const timer = setInterval(() => {
      api
        .originalsStatus()
        .then((s) => (status = s))
        .catch(() => {});
    }, POLL_MS);
    return () => clearInterval(timer);
  });

  async function start() {
    if (!plan) return;
    busy = true;
    error = null;
    try {
      status = await api.deleteOriginals(source.id, plan.through_job_id);
    } catch (e) {
      error = api.ApiError.from(e).message;
    } finally {
      busy = false;
    }
  }

  async function stop() {
    try {
      status = await api.cancelDeleteOriginals();
    } catch (e) {
      error = api.ApiError.from(e).message;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && !running && !busy) {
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
    aria-label={t("originals.title")}
    data-testid="originals-dialog"
  >
    <h2>{t("originals.title")}</h2>
    {#if finished && status}
      <p data-testid="originals-result">
        {t(
          status.state === "cancelled"
            ? "originals.resultStopped"
            : "originals.result",
          {
            photos: t("count.photos", { count: status.deleted }),
            files: t("count.files", { count: status.files }),
            size: formatSize(status.bytes),
          },
        )}
        {#if status.gone > 0}
          {t("originals.gone", {
            photos: t("count.photos", { count: status.gone }),
          })}
        {/if}
      </p>
      {#if status.kept.length > 0}
        <div class="error-text" data-testid="originals-kept">
          <p>
            {t("originals.kept", {
              photos: t("count.photos", { count: status.kept.length }),
            })}
          </p>
          <ul>
            {#each status.kept.slice(0, 5) as kept (kept.photo_id)}
              <li>{kept.reason}</li>
            {/each}
            {#if status.kept.length > 5}
              <li>{t("common.andMore", { count: status.kept.length - 5 })}</li>
            {/if}
          </ul>
        </div>
      {/if}
      <div class="actions">
        <button class="primary" onclick={onclose}>{t("common.done")}</button>
      </div>
    {:else if running && status}
      <p data-testid="originals-progress">
        {t("originals.progress", { done: status.done, total: status.total })}
      </p>
      <progress max={Math.max(status.total, 1)} value={status.done}></progress>
      <div class="actions">
        <button onclick={() => void stop()} data-testid="originals-stop"
          >{t("common.stop")}</button
        >
      </div>
    {:else if plan}
      {#if plan.photos === 0}
        <p data-testid="originals-nothing">
          {plan.changed > 0
            ? t("originals.nothingChanged", {
                photos: t("count.photos", { count: plan.changed }),
              })
            : t("originals.nothing")}
        </p>
      {:else}
        <p data-testid="originals-summary">
          <T
            key="originals.summary"
            params={{
              photos: t("count.photos", { count: plan.photos }),
              files: t("count.files", { count: plan.files }),
              size: formatSize(plan.bytes),
              path: source.path,
            }}
          />
        </p>
        <ul>
          <li>
            {t("originals.checked")}
          </li>
          {#if plan.duplicates > 0}
            <li>
              {t("originals.duplicates", {
                photos: t("count.photos", { count: plan.duplicates }),
              })}
            </li>
          {/if}
          {#if plan.changed > 0}
            <li>
              {t("originals.changed", {
                photos: t("count.photos", { count: plan.changed }),
              })}
            </li>
          {/if}
          <li>
            <T key="originals.permanent" />
          </li>
        </ul>
      {/if}
      <div class="actions">
        <button onclick={onclose} disabled={busy}>{t("common.cancel")}</button>
        {#if plan.photos > 0}
          <button
            class="danger"
            onclick={() => void start()}
            disabled={busy}
            data-testid="originals-go"
            >{busy
              ? t("common.starting")
              : t("originals.go", {
                  originals: t("count.originals", { count: plan.photos }),
                })}</button
          >
        {/if}
      </div>
    {:else if !error}
      <p class="muted">{t("common.loading")}</p>
    {/if}
    {#if error}
      <p class="error-text" role="alert">{error}</p>
      {#if !plan}
        <div class="actions">
          <button onclick={onclose}>{t("common.close")}</button>
        </div>
      {/if}
    {/if}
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

  p {
    margin: 0;
  }

  ul {
    margin: 0;
    padding-left: 1.1rem;
  }

  li + li {
    margin-top: 0.3rem;
  }

  progress {
    width: 100%;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }

  .danger {
    background: var(--danger);
    border-color: var(--danger);
    color: #fff;
  }

  .danger:disabled {
    opacity: 0.5;
  }
</style>
