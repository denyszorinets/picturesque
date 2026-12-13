<script lang="ts">
  import { T, t } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import * as api from "../api";
  import type { RejectDeletePlan, RejectDeleteStatus } from "../api";
  import { formatSize } from "../ai/models.svelte";

  interface Props {
    /** Rejected photos in the library (from the facets). */
    rejected: number;
    /** Called when photos were deleted, so the view can refresh. */
    ondeleted?: () => void;
  }

  let { rejected, ondeleted }: Props = $props();

  /** How often progress is read while deleting (events may be missed). */
  const POLL_MS = 500;

  let open = $state(false);
  let plan = $state<RejectDeletePlan | null>(null);
  let status = $state<RejectDeleteStatus | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const running = $derived(status?.state === "running");
  const finished = $derived(!!status && status.state !== "running");

  async function ask() {
    open = true;
    plan = null;
    status = null;
    error = null;
    try {
      plan = await api.planDeleteRejects();
    } catch (e) {
      error = api.ApiError.from(e).message;
    }
  }

  function close() {
    if (finished) ondeleted?.();
    open = false;
  }

  // Follows a run that is going.
  $effect(() => {
    if (!running) return;
    const timer = setInterval(() => {
      api
        .deleteRejectsStatus()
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
      status = await api.deleteRejects(plan);
    } catch (e) {
      error = api.ApiError.from(e).message;
    } finally {
      busy = false;
    }
  }

  async function stop() {
    try {
      status = await api.cancelDeleteRejects();
    } catch (e) {
      error = api.ApiError.from(e).message;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape" && !running && !busy) {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }
</script>

<svelte:window {onkeydown} />

{#if rejected > 0}
  <button
    class="small danger-text"
    onclick={() => void ask()}
    title={t("rejectsDelete.openTitle")}
    data-testid="rejects-delete-open"
    ><Icon name="trash" /> {t("rejectsDelete.open")}</button
  >
{/if}

{#if open}
  <div class="backdrop" role="presentation">
    <div
      class="dialog card"
      role="dialog"
      aria-modal="true"
      aria-label={t("rejectsDelete.title")}
      data-testid="rejects-delete-dialog"
    >
      <h2>{t("rejectsDelete.title")}</h2>
      {#if finished && status}
        <p data-testid="rejects-delete-result">
          {t(
            status.state === "cancelled"
              ? "rejectsDelete.resultStopped"
              : "rejectsDelete.result",
            {
              photos: t("count.photos", { count: status.deleted }),
              files: t("count.files", { count: status.files }),
              size: formatSize(status.bytes),
            },
          )}
          {#if status.gone > 0}
            {t("rejectsDelete.gone", { count: status.gone })}
          {/if}
        </p>
        {#if status.kept.length > 0}
          <div class="error-text" data-testid="rejects-delete-kept">
            <p>
              {t("rejectsDelete.kept", {
                photos: t("count.photos", { count: status.kept.length }),
              })}
            </p>
            <ul>
              {#each status.kept.slice(0, 5) as kept (kept.photo_id)}
                <li>{kept.reason}</li>
              {/each}
              {#if status.kept.length > 5}
                <li>
                  {t("common.andMore", { count: status.kept.length - 5 })}
                </li>
              {/if}
            </ul>
          </div>
        {/if}
        <div class="actions">
          <button class="primary" onclick={close}>{t("common.done")}</button>
        </div>
      {:else if running && status}
        <p data-testid="rejects-delete-progress">
          {t("originals.progress", { done: status.done, total: status.total })}
        </p>
        <progress max={Math.max(status.total, 1)} value={status.done}
        ></progress>
        <div class="actions">
          <button onclick={() => void stop()} data-testid="rejects-delete-stop"
            >{t("common.stop")}</button
          >
        </div>
      {:else if plan}
        {#if plan.photos === 0}
          <p data-testid="rejects-delete-nothing">
            {t("rejectsDelete.nothing")}
          </p>
        {:else}
          <p data-testid="rejects-delete-summary">
            {t("rejectsDelete.summary", {
              photos: t("count.rejectedPhotos", { count: plan.photos }),
              files: t("count.files", { count: plan.files }),
              size: formatSize(plan.bytes),
            })}
          </p>
          <ul>
            <li>
              <T key="rejectsDelete.permanent" />
            </li>
            <li>
              {t("rejectsDelete.checked")}
            </li>
            <li>
              {t("rejectsDelete.fingerprint")}
            </li>
            {#if plan.in_rejected > 0}
              <li>
                <T
                  key="rejectsDelete.inRejected"
                  params={{
                    photos: t("count.photos", { count: plan.in_rejected }),
                  }}
                />
              </li>
            {/if}
            {#if plan.missing_files > 0}
              <li>
                {t("rejectsDelete.missing", {
                  files: t("count.files", { count: plan.missing_files }),
                })}
              </li>
            {/if}
          </ul>
        {/if}
        <div class="actions">
          <button
            onclick={close}
            disabled={busy}
            data-testid="rejects-delete-cancel">{t("common.cancel")}</button
          >
          {#if plan.photos > 0}
            <button
              class="danger"
              onclick={() => void start()}
              disabled={busy}
              data-testid="rejects-delete-go"
              >{busy
                ? t("common.starting")
                : t("rejectsDelete.go", {
                    photos: t("count.photos", { count: plan.photos }),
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
            <button onclick={close}>{t("common.close")}</button>
          </div>
        {/if}
      {/if}
    </div>
  </div>
{/if}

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

  .small {
    padding: 0.2rem 0.6rem;
    font-size: 0.85rem;
  }

  .danger-text {
    color: var(--danger);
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
