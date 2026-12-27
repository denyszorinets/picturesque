<script lang="ts">
  import { T, t } from "../i18n";
  import type { TemplatePresetView, TemplatePreview } from "../api";
  import PathInput from "../components/PathInput.svelte";
  import { exampleLabel, presetLabel } from "./templates";
  import type { SettingsForm } from "./settings-form.svelte";

  interface Props {
    form: SettingsForm;
    presets: TemplatePresetView[];
    /** The template's example paths, or its error. */
    preview: TemplatePreview | null;
  }

  let { form, presets, preview }: Props = $props();

  const presetId = $derived(
    presets.find((p) => p.template === form.template.trim())?.id ?? "custom",
  );

  function choosePreset(id: string) {
    const preset = presets.find((p) => p.id === id);
    if (preset) form.template = preset.template;
  }
</script>

<div class="field">
  <span class="label">{t("settings.libraryFolder")}</span>
  <PathInput
    label={t("settings.libraryFolderInput")}
    bind:value={form.libraryRoot}
    testid="library-root"
  />
  <p class="hint muted">
    <T key="settings.libraryFolderHint" />
  </p>
</div>

<div class="field">
  <label class="label" for="preset">{t("settings.folderStructure")}</label>
  <select
    id="preset"
    value={presetId}
    onchange={(e) => choosePreset(e.currentTarget.value)}
  >
    {#each presets as preset (preset.id)}
      <option value={preset.id}>{presetLabel(preset)}</option>
    {/each}
    <option value="custom" disabled={presetId !== "custom"}
      >{t("settings.custom")}</option
    >
  </select>
  <input
    type="text"
    aria-label={t("settings.pathTemplate")}
    bind:value={form.template}
    spellcheck="false"
    data-testid="path-template"
  />

  {#if preview?.error}
    <p class="error-text" role="alert" data-testid="template-error">
      {preview.error}
    </p>
  {:else if preview}
    <ul class="examples" data-testid="template-preview">
      {#each preview.examples as example (example.description)}
        <li>
          <span class="muted">{exampleLabel(example.description)}</span>
          {#each example.paths as path (path)}
            <code>{path}</code>
          {/each}
        </li>
      {/each}
    </ul>
  {/if}
</div>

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

  .examples {
    list-style: none;
    margin: 0;
    padding: 0.6rem 0.7rem;
    background: var(--surface-2);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    font-size: 0.85rem;
  }

  .examples li {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    overflow-wrap: anywhere;
  }
</style>
