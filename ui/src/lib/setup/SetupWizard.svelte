<script lang="ts">
  import { T, t } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import * as api from "../api";
  import type {
    DeleteAfterImport,
    ImportSource,
    Settings,
    TemplatePresetView,
  } from "../api";
  import ModelList from "../ai/ModelList.svelte";
  import PathInput from "../components/PathInput.svelte";
  import { presetLabel } from "../settings/templates";
  import ImmediateDeleteConfirm from "../activity/ImmediateDeleteConfirm.svelte";

  interface Props {
    /** Called when the wizard is finished or closed. */
    onclose: () => void;
    /** Called after a folder was opened to cull in place instead. */
    onopened?: (settings: Settings) => void;
  }

  let { onclose, onopened }: Props = $props();

  /** Instead of a library: cull a folder where it is (ADR-0013). */
  let inPlace = $state(false);
  let folderDraft = $state("");
  /** Choosing deleting right after importing waits for a confirmation. */
  let confirmingImmediate = $state(false);

  async function openInPlace(path: string) {
    if (!path.trim()) return;
    await run(async () => {
      const settings = await api.openFolder(path.trim());
      onopened?.(settings);
    });
  }

  async function chooseInPlace() {
    const picked = await api.pickFolders({
      multiple: false,
      title: t("session.folderInput"),
    });
    if (picked === null) inPlace = true;
    else if (picked[0]) await openInPlace(picked[0]);
  }

  const STEPS = [
    "setup.step.output",
    "setup.step.photos",
    "setup.step.models",
  ] as const;
  let step = $state(0);

  let saved = $state<Settings | null>(null);
  let presets = $state<TemplatePresetView[]>([]);
  let examples = $state<Record<string, string>>({});
  let libraryRoot = $state("");
  let template = $state("");
  let sources = $state<ImportSource[]>([]);
  let draft = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  const hasLibrary = $derived(!!saved?.library_root);
  const last = $derived(step === STEPS.length - 1);
  const canGoOn = $derived(
    saved !== null && (step !== 0 || libraryRoot.trim() !== ""),
  );

  $effect(() => {
    Promise.all([api.getSettings(), api.templatePresets()])
      .then(([settings, list]) => {
        saved = settings;
        presets = list;
        // Use the same sample photo and renderer as the template editor.
        for (const preset of list) {
          void api
            .previewTemplate(preset.template)
            .then((preview) => {
              const paths = preview.examples[0]?.paths;
              const path = paths?.find((p) => p.endsWith(".JPG")) ?? paths?.[0];
              if (path) examples[preset.id] = path;
            })
            .catch(() => {
              // A preview failure should not block choosing a folder.
            });
        }
        libraryRoot = settings.library_root ?? "";
        template = settings.path_template;
      })
      .catch((e: unknown) => (error = api.ApiError.from(e).message));
    loadSources();
  });

  function loadSources() {
    api
      .listImportSources()
      .then((list) => (sources = list))
      .catch((e: unknown) => (error = api.ApiError.from(e).message));
  }

  /** Runs a step's change; stays on the step and shows why if it fails. */
  async function run(change: () => Promise<void>): Promise<boolean> {
    busy = true;
    error = null;
    try {
      await change();
      return true;
    } catch (e) {
      error = api.ApiError.from(e).message;
      return false;
    } finally {
      busy = false;
    }
  }

  function saveLibrary(): Promise<boolean> {
    return run(async () => {
      if (!saved) return;
      const update: api.SettingsUpdate = {};
      const root = libraryRoot.trim();
      if (root !== (saved.library_root ?? "")) update.library_root = root;
      if (template !== saved.path_template) update.path_template = template;
      if (Object.keys(update).length > 0)
        saved = await api.updateSettings(update);
    });
  }

  /** Saves the choice about offering to delete originals after importing. */
  async function chooseOriginals(choice: DeleteAfterImport) {
    await run(async () => {
      saved = await api.updateSettings({ delete_after_import: choice });
    });
  }

  async function addSources(paths: string[]) {
    const added = await run(async () => {
      for (const path of paths.map((p) => p.trim()).filter(Boolean))
        await api.addImportSource(path);
    });
    if (added) draft = "";
    loadSources();
  }

  async function next() {
    if (step === 0 && !(await saveLibrary())) return;
    if (last) onclose();
    else step += 1;
  }

  function skip() {
    error = null;
    if (last) onclose();
    else step += 1;
  }

  function onkeydown(e: KeyboardEvent) {
    // Escape closes the confirmation first, not the wizard behind it.
    if (e.key === "Escape" && !confirmingImmediate) {
      e.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop" role="presentation">
  <div
    class="dialog card"
    role="dialog"
    aria-modal="true"
    aria-labelledby="setup-title"
    data-testid="setup-wizard"
  >
    <header>
      <div>
        <h2 id="setup-title">{t("setup.title")}</h2>
        <p class="muted step">
          {t("setup.stepOf", { step: step + 1, total: STEPS.length })}
        </p>
      </div>
      <button class="close" aria-label={t("common.close")} onclick={onclose}
        ><Icon name="x-mark" /></button
      >
    </header>

    <ol class="progress" aria-label={t("setup.steps")}>
      {#each STEPS as label, i (label)}
        <li class:done={i < step} class:current={i === step}>{t(label)}</li>
      {/each}
    </ol>

    {#if !saved}
      {#if !error}<p class="muted">{t("common.loading")}</p>{/if}
    {:else if step === 0}
      <section aria-label={t("setup.step.output")}>
        <h3>{t("setup.outputTitle")}</h3>
        <p class="muted">
          <T key="setup.outputHint" />
        </p>
        <p class="safe" data-testid="setup-copy-only">
          {t("setup.copyOnly")}
        </p>
        <PathInput
          label={t("setup.step.output")}
          bind:value={libraryRoot}
          testid="setup-library-root"
          onsubmit={() => canGoOn && void next()}
        />
        <div class="in-place" data-testid="setup-in-place">
          {#if inPlace}
            <PathInput
              label={t("session.folderInput")}
              bind:value={folderDraft}
              onsubmit={(p) => void openInPlace(p)}
              testid="setup-in-place-path"
            />
            <button
              class="small"
              disabled={busy || !folderDraft.trim()}
              onclick={() => void openInPlace(folderDraft)}
              >{t("session.open")}</button
            >
          {:else}
            <button
              class="link"
              disabled={busy}
              onclick={() => void chooseInPlace()}
              data-testid="setup-open-folder">{t("setup.inPlace")}</button
            >
            <span class="muted small-note">{t("setup.inPlaceHint")}</span>
          {/if}
        </div>
        <fieldset>
          <legend>{t("setup.sortInto")}</legend>
          {#each presets as preset (preset.id)}
            <label class="preset">
              <input
                type="radio"
                name="setup-preset"
                value={preset.template}
                bind:group={template}
              />
              <span class="preset-text">
                <span>{presetLabel(preset)}</span>
                {#if examples[preset.id]}
                  <code>{examples[preset.id]}</code>
                {/if}
              </span>
            </label>
          {/each}
        </fieldset>
      </section>
    {:else if step === 1}
      <section aria-label={t("setup.step.photos")}>
        <h3>{t("setup.photosTitle")}</h3>
        <p class="muted">
          <T key="setup.photosHint" />
        </p>
        <p class="safe">
          {t("setup.readOnly")}
        </p>
        <div class="originals">
          <label for="setup-originals">{t("settings.afterImport")}</label>
          <select
            id="setup-originals"
            value={confirmingImmediate
              ? "immediately"
              : (saved?.delete_after_import ?? "never")}
            onchange={(e) => {
              const choice = e.currentTarget.value as DeleteAfterImport;
              if (choice === "immediately") confirmingImmediate = true;
              else void chooseOriginals(choice);
            }}
            disabled={busy || saved === null}
            data-testid="setup-delete-originals"
          >
            <option value="never">{t("settings.afterImport.never")}</option>
            <option value="ask">{t("settings.afterImport.ask")}</option>
            <option value="immediately"
              >{t("settings.afterImport.immediately")}</option
            >
          </select>
          <p class="muted">
            {t("setup.originalsHint")}
          </p>
        </div>
        {#if !hasLibrary}
          <p class="notice" data-testid="setup-needs-library">
            {t("setup.needsLibrary")}
          </p>
        {/if}
        {#if sources.length > 0}
          <ul class="sources" data-testid="setup-sources">
            {#each sources as source (source.id)}
              <li><code>{source.path}</code></li>
            {/each}
          </ul>
        {/if}
        <div class="add">
          <PathInput
            label={t("activity.folderToImport")}
            bind:value={draft}
            multiple
            onpick={(paths) => void addSources(paths)}
            onsubmit={(path) => void addSources([path])}
            testid="setup-source"
          />
          <button
            onclick={() => void addSources([draft])}
            disabled={busy || draft.trim() === ""}
            data-testid="setup-add-source">{t("setup.add")}</button
          >
        </div>
      </section>
    {:else}
      <section aria-label={t("setup.step.models")}>
        <h3>{t("setup.modelsTitle")}</h3>
        <p class="muted">
          {t("setup.modelsHint")}
        </p>
        <ModelList />
      </section>
    {/if}

    {#if error}
      <p class="error-text" role="alert">{error}</p>
    {/if}

    <footer>
      {#if step > 0}
        <button onclick={() => (step -= 1)} disabled={busy}
          >{t("setup.back")}</button
        >
      {/if}
      <span class="spacer"></span>
      {#if !last}
        <button onclick={skip} disabled={busy} data-testid="setup-skip"
          >{t("setup.skip")}</button
        >
      {/if}
      <button
        class="primary"
        onclick={() => void next()}
        disabled={busy || !canGoOn}
        data-testid="setup-next"
        >{last ? t("common.done") : t("setup.next")}</button
      >
    </footer>
  </div>
</div>

{#if confirmingImmediate}
  <ImmediateDeleteConfirm
    onconfirm={() => {
      confirmingImmediate = false;
      void chooseOriginals("immediately");
    }}
    oncancel={() => (confirmingImmediate = false)}
  />
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 30;
    display: grid;
    place-items: center;
    background: var(--scrim);
  }

  .dialog {
    width: min(38rem, calc(100vw - 2rem));
    max-height: calc(100vh - 2rem);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    background: var(--bg);
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
  }

  h2 {
    font-size: 1.2rem;
  }

  h3 {
    font-size: 1rem;
    margin-bottom: 0.3rem;
  }

  .step {
    margin: 0.15rem 0 0;
    font-size: 0.85rem;
  }

  .close {
    border: none;
    background: none;
    color: var(--muted);
  }

  .progress {
    display: flex;
    gap: 0.4rem;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 0.82rem;
  }

  .progress li {
    flex: 1;
    padding-top: 0.35rem;
    border-top: 3px solid var(--border);
    color: var(--muted);
  }

  .progress li.done {
    border-color: var(--accent);
  }

  .progress li.current {
    border-color: var(--accent);
    color: var(--fg);
    font-weight: 600;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }

  section p {
    margin: 0;
  }

  fieldset {
    border: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }

  legend {
    font-weight: 600;
    margin-bottom: 0.3rem;
  }

  .preset {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
  }

  .preset-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .preset code {
    overflow-wrap: anywhere;
    color: var(--muted);
    font-family: inherit;
    font-size: 0.88rem;
    line-height: 1.45;
  }

  .sources {
    margin: 0;
    padding-left: 1.2rem;
  }

  .add {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }

  .add :global(.path-input) {
    flex: 1;
  }

  .safe {
    padding: 0.5rem 0.7rem;
    border-left: 3px solid var(--accent);
    border-radius: 4px;
    background: var(--surface-2);
  }

  .notice {
    padding: 0.5rem 0.7rem;
    border-radius: 6px;
    background: var(--surface-2);
  }

  footer {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }

  .spacer {
    flex: 1;
  }

  .in-place {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem 0.6rem;
    margin: 0.8rem 0;
  }

  .small-note {
    font-size: 0.82rem;
  }
</style>
