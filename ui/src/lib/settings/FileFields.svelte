<script lang="ts">
  import { T, t, type MessageKey } from "../i18n";
  import type { ColorLabel, DeleteAfterImport } from "../api";
  import ForgetDeletedRejects from "./ForgetDeletedRejects.svelte";
  import ImmediateDeleteConfirm from "../activity/ImmediateDeleteConfirm.svelte";
  import type { SettingsForm } from "./settings-form.svelte";

  /** Rescanning, pairs, sidecars, colour labels and deleting originals. */
  interface Props {
    form: SettingsForm;
  }

  let { form }: Props = $props();

  const LABELS: {
    value: ColorLabel | "";
    label: Extract<MessageKey, `settings.colour.${string}`>;
  }[] = [
    { value: "", label: "settings.colour.none" },
    { value: "red", label: "settings.colour.red" },
    { value: "yellow", label: "settings.colour.yellow" },
    { value: "green", label: "settings.colour.green" },
    { value: "blue", label: "settings.colour.blue" },
    { value: "purple", label: "settings.colour.purple" },
  ];

  /** Choosing deleting right after importing waits for a confirmation. */
  let confirmingImmediate = $state(false);

  const label = (value: string) => (value || null) as ColorLabel | null;
</script>

<div class="field">
  <label class="inline">
    <span class="label">{t("settings.rescan")}</span>
    <input
      type="number"
      min="0"
      max="1440"
      bind:value={form.rescanMinutes}
      data-testid="rescan-minutes"
    />
    {t("settings.minutes")}
  </label>
  <p class="hint muted">
    {t("settings.rescanHint")}
  </p>
</div>

<div class="field">
  <label class="label" for="pair-view">{t("settings.pairs")}</label>
  <select id="pair-view" bind:value={form.pairView} data-testid="pair-view">
    <option value="image">{t("settings.pairs.image")}</option>
    <option value="raw">{t("settings.pairs.raw")}</option>
  </select>
  <p class="hint muted">
    <T key="settings.pairsHint" />
  </p>
</div>

<div class="field">
  <label class="label" for="sidecar-naming">{t("settings.sidecars")}</label>
  <select
    id="sidecar-naming"
    bind:value={form.sidecarNaming}
    data-testid="sidecar-naming"
  >
    <option value="file_extension">IMG_0042.CR3.xmp (darktable, digiKam)</option
    >
    <option value="base_name">IMG_0042.xmp (Lightroom, Bridge)</option>
  </select>
  <p class="hint muted">
    {t("settings.sidecarsHint")}
  </p>
</div>

<div class="field">
  <span class="label">{t("settings.colourLabels")}</span>
  <div class="labels">
    <label>
      {t("settings.colourLabels.picks")}

      <select
        value={form.pickLabel ?? ""}
        onchange={(e) => (form.pickLabel = label(e.currentTarget.value))}
        data-testid="pick-label"
      >
        {#each LABELS as option (option.value)}
          <option value={option.value}>{t(option.label)}</option>
        {/each}
      </select>
    </label>
    <label>
      {t("settings.colourLabels.auto")}

      <select
        value={form.autoLabel ?? ""}
        onchange={(e) => (form.autoLabel = label(e.currentTarget.value))}
        data-testid="auto-pick-label"
      >
        {#each LABELS as option (option.value)}
          <option value={option.value}>{t(option.label)}</option>
        {/each}
      </select>
    </label>
  </div>
  <p class="hint muted">
    {t("settings.colourLabelsHint")}
  </p>
</div>

<div class="field">
  <label class="label" for="delete-after-import"
    >{t("settings.afterImport")}</label
  >
  <select
    id="delete-after-import"
    value={confirmingImmediate ? "immediately" : form.deleteAfterImport}
    onchange={(e) => {
      const choice = e.currentTarget.value as DeleteAfterImport;
      // Permanent: confirmed before it can be saved.
      if (choice === "immediately") confirmingImmediate = true;
      else form.deleteAfterImport = choice;
    }}
    data-testid="delete-after-import"
  >
    <option value="never">{t("settings.afterImport.never")}</option>
    <option value="ask">{t("settings.afterImport.ask")}</option>
    <option value="immediately">{t("settings.afterImport.immediately")}</option>
  </select>
  <p class="hint muted">
    <T key="settings.afterImportHint" />
  </p>
</div>

<div class="field">
  <label class="label" for="delete-after-copy">{t("settings.afterCopy")}</label>
  <select
    id="delete-after-copy"
    bind:value={form.deleteAfterCopy}
    data-testid="delete-after-copy"
  >
    <option value="verified">{t("settings.afterCopy.verified")}</option>
    <option value="verified_and_rejects"
      >{t("settings.afterCopy.verifiedAndRejects")}</option
    >
    <option value="never">{t("settings.afterCopy.never")}</option>
  </select>
  <p class="hint muted">
    <T key="settings.afterCopyHint" />
  </p>
  <ForgetDeletedRejects />
</div>

{#if confirmingImmediate}
  <ImmediateDeleteConfirm
    onconfirm={() => {
      form.deleteAfterImport = "immediately";
      confirmingImmediate = false;
    }}
    oncancel={() => (confirmingImmediate = false)}
  />
{/if}

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .label {
    font-weight: 600;
    font-size: 0.9rem;
  }

  .hint {
    margin: 0;
    font-size: 0.85rem;
  }

  .inline {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
  }

  .inline input {
    width: 5rem;
  }

  .labels {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1.4rem;
  }

  .labels label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
</style>
