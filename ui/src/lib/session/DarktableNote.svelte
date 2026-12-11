<script lang="ts">
  import { T, t } from "../i18n";
  import ExternalLink from "../components/ExternalLink.svelte";
  import { DARKTABLE_GUIDE } from "../help/shortcuts";

  const KEY = "picturesque.darktable-note-dismissed";

  function dismissed(): boolean {
    try {
      return localStorage.getItem(KEY) === "1";
    } catch {
      return false;
    }
  }

  let hidden = $state(dismissed());

  function dismiss() {
    hidden = true;
    try {
      localStorage.setItem(KEY, "1");
    } catch {
      // Shown again next time; harmless.
    }
  }
</script>

{#if !hidden}
  <aside class="note" data-testid="darktable-note">
    <p>
      <T key="darktable.note" />
      <ExternalLink href={DARKTABLE_GUIDE}>{t("darktable.how")}</ExternalLink>
    </p>
    <button
      class="link"
      onclick={dismiss}
      aria-label={t("darktable.hide")}
      data-testid="darktable-note-dismiss">{t("darktable.gotIt")}</button
    >
  </aside>
{/if}

<style>
  .note {
    display: flex;
    align-items: center;
    gap: 1rem;
    padding: 0.5rem 0.9rem;
    border-radius: var(--radius);
    background: var(--surface-2);
    font-size: 0.88rem;
  }

  .note p {
    margin: 0;
    flex: 1;
  }
</style>
