<script lang="ts">
  import { t } from "../i18n";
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
    {t("settings.forgetRejects.remembered", { count: remembered })}
    <button
      class="link"
      onclick={() => void forget()}
      data-testid="forget-deleted-rejects-go"
      >{t("settings.forgetRejects.forget")}</button
    >
    {t("settings.forgetRejects.after")}
  </p>
{/if}
{#if error}
  <p class="error-text" role="alert">{error}</p>
{/if}
