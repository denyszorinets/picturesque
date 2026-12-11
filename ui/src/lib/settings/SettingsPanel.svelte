<script lang="ts">
  import { i18n, LANGUAGES, T, t } from "../i18n";
  import {
    aiStatus,
    ApiError,
    criticStatus,
    getSettings,
    previewTemplate,
    reanalyzePhotos,
    tasteStatus,
    templatePresets,
    updateSettings,
    type AiStatus,
    type BackgroundCritiqueStatus,
    type CriticStatus,
    type Settings,
    type TasteStatus,
    type TemplatePresetView,
    type TemplatePreview,
  } from "../api";
  import { SettingsForm } from "./settings-form.svelte";
  import AiFields from "./AiFields.svelte";
  import FileFields from "./FileFields.svelte";
  import LibraryFields from "./LibraryFields.svelte";
  import SeriesFields from "./SeriesFields.svelte";
  import TasteFields from "./TasteFields.svelte";
  import CriticFields from "../ai/CriticFields.svelte";
  import Reanalyze from "../analysis/Reanalyze.svelte";

  interface Props {
    /** Called whenever settings are loaded or saved. */
    onchange?: (settings: Settings) => void;
    /** Opens the setup wizard. */
    onsetup?: () => void;
    /** Shows the culling tour again. */
    ontour?: () => void;
    /** Whether a folder is culled in place (library settings do not apply). */
    inFolder?: boolean;
    /** Progress of the background critic, from the app. */
    critiqueProgress?: BackgroundCritiqueStatus | null;
  }

  let {
    onchange,
    onsetup,
    ontour,
    inFolder = false,
    critiqueProgress = null,
  }: Props = $props();

  const form = new SettingsForm();
  let presets = $state<TemplatePresetView[]>([]);
  let taste = $state<TasteStatus | null>(null);
  let criticState = $state<CriticStatus | null>(null);
  let ai = $state<AiStatus | null>(null);
  let preview = $state<TemplatePreview | null>(null);
  let error = $state<string | null>(null);
  /** Shown after saving; a key, so it follows a change of language. */
  let notice = $state<"settings.saved" | null>(null);
  let saving = $state(false);

  $effect(() => {
    Promise.all([getSettings(), templatePresets()])
      .then(([settings, list]) => {
        presets = list;
        apply(settings);
      })
      .catch((e: unknown) => (error = ApiError.from(e).message));
  });

  function loadTaste() {
    tasteStatus()
      .then((status) => (taste = status))
      .catch(() => {});
  }

  /** Asks the critic's server about the saved settings. */
  function loadCritic() {
    criticState = null;
    criticStatus()
      .then((status) => (criticState = status))
      .catch((e: unknown) => (error = ApiError.from(e).message));
  }

  /** Probes the provider; slow the first time (it loads a test model). */
  function loadAi() {
    aiStatus()
      .then((status) => (ai = status))
      .catch((e: unknown) => (error = ApiError.from(e).message));
  }

  // Live preview, debounced while typing.
  $effect(() => {
    const current = form.template;
    const timer = setTimeout(() => {
      previewTemplate(current)
        .then((p) => {
          if (current === form.template) preview = p;
        })
        .catch(() => {});
    }, 200);
    return () => clearTimeout(timer);
  });

  function apply(settings: Settings) {
    form.load(settings);
    loadAi();
    loadTaste();
    loadCritic();
    onchange?.(settings);
  }

  async function save() {
    if (!form.saved) return;
    saving = true;
    error = null;
    notice = null;
    try {
      apply(await updateSettings(form.update()));
      notice = "settings.saved";
    } catch (e) {
      error = ApiError.from(e).message;
    } finally {
      saving = false;
    }
  }
</script>

<section class="card settings" aria-labelledby="settings-title">
  <div class="title">
    <h2 id="settings-title">{t("settings.title")}</h2>
    <span class="title-actions">
      {#if ontour}
        <button class="small" onclick={ontour} data-testid="open-tour"
          >{t("settings.showTour")}</button
        >
      {/if}
      {#if onsetup}
        <button class="small" onclick={onsetup} data-testid="open-setup"
          >{t("settings.runSetup")}</button
        >
      {/if}
    </span>
  </div>

  <div class="field">
    <label class="label" for="language">{t("settings.language")}</label>
    <select
      id="language"
      value={i18n.chosen ?? ""}
      onchange={(e) => i18n.choose(e.currentTarget.value || null)}
      data-testid="language"
    >
      <option value=""
        >{t("language.system", { name: LANGUAGES[i18n.system]!.name })}</option
      >
      {#each Object.entries(LANGUAGES) as [code, language] (code)}
        <option value={code}>{language.name}</option>
      {/each}
    </select>
    <p class="hint muted">{t("settings.languageHint")}</p>
  </div>

  {#if inFolder}
    <p class="notice" data-testid="settings-in-folder">
      <T
        key="settings.inFolder"
        params={{ folder: form.saved?.open_folder ?? "" }}
      />
    </p>
  {:else}
    <LibraryFields {form} {presets} {preview} />
  {/if}

  <FileFields {form} />

  <SeriesFields
    bind:maxGap={form.maxGap}
    bind:maxDistance={form.maxDistance}
    bind:gpsJump={form.gpsJump}
    bind:poseDeg={form.poseDeg}
    bind:viewDeg={form.viewDeg}
    bind:weights={form.weights}
    bind:autoPick={form.autoPick}
    bind:autoPickPercent={form.autoPickPercent}
    bind:suggestRejects={form.suggestRejects}
  />

  <div class="field">
    <span class="label">{t("settings.analysis")}</span>
    <p class="hint muted">
      {t("settings.analysisHint")}
    </p>
    <Reanalyze
      reanalyze={reanalyzePhotos}
      label={t("settings.reanalyze")}
      confirm={t("settings.reanalyzeConfirm")}
    />
  </div>

  <AiFields
    bind:provider={form.provider}
    bind:detectPoses={form.detectPoses}
    {ai}
  />

  <div class="field">
    <TasteFields
      bind:percent={form.tastePercent}
      bind:shared={form.tasteShared}
      {taste}
    />
  </div>

  <div class="field">
    <span class="label">{t("settings.critic")}</span>
    <CriticFields
      bind:enabled={form.critic.enabled}
      bind:backend={form.critic.backend}
      bind:server={form.critic.server}
      bind:model={form.critic.model}
      bind:preset={form.critic.preset}
      bind:rubric={form.critic.rubric}
      bind:background={form.critic.background}
      bind:intensity={form.critic.intensity}
      bind:scorePercent={form.critic.scorePercent}
      bind:potentialPercent={form.critic.potentialPercent}
      progress={critiqueProgress}
      status={criticState}
      oncheck={loadCritic}
      unsaved={form.criticChanged}
    />
  </div>

  <div class="actions">
    <button
      class="primary"
      onclick={save}
      disabled={!form.dirty || saving || !!preview?.error || !form.valid}
      data-testid="save-settings"
    >
      {t("settings.save")}
    </button>
    {#if error}
      <span class="error-text" role="alert" data-testid="settings-error"
        >{error}</span
      >
    {:else if notice && !form.dirty}
      <span class="muted">{t(notice)}</span>
    {/if}
  </div>
</section>

<style>
  .title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }

  .title-actions {
    display: flex;
    gap: 0.5rem;
  }

  .title .small {
    padding: 0.2rem 0.6rem;
    font-size: 0.85rem;
  }

  .settings {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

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

  .actions {
    display: flex;
    align-items: center;
    gap: 0.8rem;
  }

  .notice {
    padding: 0.7rem 0.9rem;
    border-radius: var(--radius);
    background: var(--surface-2);
  }
</style>
