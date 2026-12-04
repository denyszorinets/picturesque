<script lang="ts">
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

  function plural(n: number, word: string): string {
    return `${n} ${word}${n === 1 ? "" : "s"}`;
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
    title="Delete rejected photos from the library and the disk, for good, to free space"
    data-testid="rejects-delete-open"
    ><Icon name="trash" /> Delete rejects…</button
  >
{/if}

{#if open}
  <div class="backdrop" role="presentation">
    <div
      class="dialog card"
      role="dialog"
      aria-modal="true"
      aria-label="Delete rejects"
      data-testid="rejects-delete-dialog"
    >
      <h2>Delete rejects</h2>
      {#if finished && status}
        <p data-testid="rejects-delete-result">
          {status.state === "cancelled" ? "Stopped. " : ""}Deleted
          {plural(status.deleted, "photo")} ({plural(status.files, "file")},
          {formatSize(status.bytes)} freed).
          {#if status.gone > 0}
            {plural(status.gone, "photo")} had no files left and
            {status.gone === 1 ? "was" : "were"} removed from the library.
          {/if}
        </p>
        {#if status.kept.length > 0}
          <div class="error-text" data-testid="rejects-delete-kept">
            <p>{plural(status.kept.length, "photo")} kept:</p>
            <ul>
              {#each status.kept.slice(0, 5) as kept (kept.photo_id)}
                <li>{kept.reason}</li>
              {/each}
              {#if status.kept.length > 5}
                <li>and {status.kept.length - 5} more</li>
              {/if}
            </ul>
          </div>
        {/if}
        <div class="actions">
          <button class="primary" onclick={close}>Done</button>
        </div>
      {:else if running && status}
        <p data-testid="rejects-delete-progress">
          Checking and deleting… {status.done} of {status.total}
        </p>
        <progress max={Math.max(status.total, 1)} value={status.done}
        ></progress>
        <div class="actions">
          <button onclick={() => void stop()} data-testid="rejects-delete-stop"
            >Stop</button
          >
        </div>
      {:else if plan}
        {#if plan.photos === 0}
          <p data-testid="rejects-delete-nothing">No rejected photos.</p>
        {:else}
          <p data-testid="rejects-delete-summary">
            Deletes {plural(plan.photos, "rejected photo")} ({plural(
              plan.files,
              "file",
            )}, {formatSize(plan.bytes)}) from your library and your disk:
          </p>
          <ul>
            <li>
              <strong>Deleting is permanent</strong>: the files do not go to the
              trash, and this cannot be undone.
            </li>
            <li>
              Each photo is checked first: it must still be a reject and its
              files unchanged since the import. Otherwise it stays.
            </li>
            <li>
              Pictures, scores and sidecars go with it. Only a fingerprint of
              each file is kept, so importing the same file again is skipped
              (Settings can forget them).
            </li>
            {#if plan.in_rejected > 0}
              <li>
                {plural(plan.in_rejected, "photo")} are in
                <code>_Rejected</code>.
              </li>
            {/if}
            {#if plan.missing_files > 0}
              <li>
                {plural(plan.missing_files, "file")} are missing already.
              </li>
            {/if}
          </ul>
        {/if}
        <div class="actions">
          <button
            onclick={close}
            disabled={busy}
            data-testid="rejects-delete-cancel">Cancel</button
          >
          {#if plan.photos > 0}
            <button
              class="danger"
              onclick={() => void start()}
              disabled={busy}
              data-testid="rejects-delete-go"
              >{busy
                ? "Starting…"
                : `Delete ${plural(plan.photos, "photo")} permanently`}</button
            >
          {/if}
        </div>
      {:else if !error}
        <p class="muted">Loading…</p>
      {/if}
      {#if error}
        <p class="error-text" role="alert">{error}</p>
        {#if !plan}
          <div class="actions"><button onclick={close}>Close</button></div>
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
