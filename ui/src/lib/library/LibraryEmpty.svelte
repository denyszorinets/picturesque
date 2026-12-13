<script lang="ts">
  import { t } from "../i18n";

  /** What the library shows before it has any photos. */
  interface Props {
    importing: boolean;
    hasLibrary: boolean;
    inFolder: boolean;
    onimport?: () => void;
    onsetup?: () => void;
  }

  let { importing, hasLibrary, inFolder, onimport, onsetup }: Props = $props();
</script>

<div class="empty card" data-testid="library-empty">
  {#if importing}
    <h2>{t("library.importing")}</h2>
    <p class="muted">{t("library.importingHint")}</p>
    <button onclick={() => onimport?.()}>{t("library.showActivity")}</button>
  {:else if !hasLibrary}
    <h2>{t("library.needsLibrary")}</h2>
    <p class="muted">
      {t("library.needsLibraryHint")}
    </p>
    <button class="primary" onclick={() => onsetup?.()}
      >{t("activity.setUp")}</button
    >
  {:else if inFolder}
    <h2>{t("library.emptyFolder")}</h2>
    <p class="muted">
      {t("library.emptyFolderHint")}
    </p>
  {:else}
    <h2>{t("library.empty")}</h2>
    <p class="muted">
      {t("library.emptyHint")}
    </p>
    <button class="primary" onclick={() => onimport?.()}
      >{t("library.addImport")}</button
    >
  {/if}
</div>

<style>
  .empty {
    max-width: 28rem;
    margin: 3rem auto;
    text-align: center;
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
    align-items: center;
  }

  .empty p {
    margin: 0;
  }
</style>
