<script lang="ts">
  import * as api from "../api";

  /** Deleted rejects whose files are remembered, or null while unknown. */
  let remembered = $state<number | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    api
      .planDeleteRejects()
      .then((p) => (remembered = p.remembered))
      // Not available in a folder session.
      .catch(() => (remembered = null));
  });

  async function forget() {
    error = null;
    try {
      await api.forgetDeletedRejects();
      remembered = 0;
    } catch (e) {
      error = api.ApiError.from(e).message;
    }
  }
</script>

{#if remembered !== null && remembered > 0}
  <p class="hint muted" data-testid="forget-deleted-rejects">
    {remembered} deleted {remembered === 1 ? "file is" : "files are"} remembered,
    so importing {remembered === 1 ? "it" : "them"} again is skipped.
    <button
      class="link"
      onclick={() => void forget()}
      data-testid="forget-deleted-rejects-go">Forget</button
    >
    to import them again.
  </p>
{/if}
{#if error}
  <p class="error-text" role="alert">{error}</p>
{/if}
