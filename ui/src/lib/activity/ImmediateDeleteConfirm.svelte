<script lang="ts">
  import { T, t } from "../i18n";
  interface Props {
    /** Where it applies, for the text: a folder path, or all folders. */
    scope?: string | null;
    onconfirm: () => void;
    oncancel: () => void;
  }

  let { scope = null, onconfirm, oncancel }: Props = $props();

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") oncancel();
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop" role="presentation">
  <div
    class="dialog card"
    role="dialog"
    aria-modal="true"
    aria-label={t("immediate.label")}
    data-testid="immediate-dialog"
  >
    <h2>{t("immediate.title")}</h2>
    <p>
      {#if scope}<T
          key="immediate.scope"
          params={{ folder: scope }}
        />{:else}{t("immediate.anyFolder")}{/if}
    </p>
    <ul>
      <li>
        <T key="immediate.permanent" />
      </li>
      <li>
        {t("immediate.checked")}
      </li>
      <li>
        {t("immediate.backup")}
      </li>
    </ul>
    <div class="actions">
      <button onclick={oncancel} data-testid="immediate-cancel"
        >{t("common.cancel")}</button
      >
      <button class="danger" onclick={onconfirm} data-testid="immediate-confirm"
        >{t("immediate.confirm")}</button
      >
    </div>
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
</style>
