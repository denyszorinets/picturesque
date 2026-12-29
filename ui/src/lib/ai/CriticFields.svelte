<script lang="ts">
  import { T, t, type MessageKey } from "../i18n";
  import type {
    BackgroundCritiqueStatus,
    CriticEngine,
    CriticIntensity,
    CriticPreset,
    CriticStatus,
  } from "../api";
  import BackgroundCritiqueFields from "./BackgroundCritiqueFields.svelte";

  interface Props {
    enabled: boolean;
    backend: CriticEngine;
    server: string;
    model: string;
    preset: CriticPreset;
    /** `""` uses the default rubric. */
    rubric: string;
    background: boolean;
    intensity: CriticIntensity;
    /** Share of critiques in the aesthetic score, in percent. */
    scorePercent: number | null;
    /** Share of a RAW file's potential in its critique rating, in percent. */
    potentialPercent: number | null;
    /** Background critique progress; `null` while unknown. */
    progress: BackgroundCritiqueStatus | null;
    /** For the saved settings; `null` while unknown. */
    status: CriticStatus | null;
    /** Asks the server again (for the saved settings). */
    oncheck: () => void;
    /** Whether the fields differ from the saved settings. */
    unsaved: boolean;
  }

  let {
    enabled = $bindable(),
    backend = $bindable(),
    server = $bindable(),
    model = $bindable(),
    preset = $bindable(),
    rubric = $bindable(),
    background = $bindable(),
    intensity = $bindable(),
    scorePercent = $bindable(),
    potentialPercent = $bindable(),
    progress,
    status,
    oncheck,
    unsaved,
  }: Props = $props();

  const local = $derived(isLocal(server));
  /** Installed models first, then suggested ones not installed. */
  const choices = $derived([
    ...(status?.models ?? []),
    ...(status?.suggested ?? [])
      .map((s) => s.name)
      .filter((n) => !(status?.models ?? []).includes(n)),
  ]);

  /** Mirrors the server's check (`critic::is_local`) for an instant hint. */
  function isLocal(url: string): boolean {
    let host: string;
    try {
      host = new URL(url).hostname.replace(/^\[|\]$/g, "");
    } catch {
      return true;
    }
    return (
      host.toLowerCase() === "localhost" ||
      host === "::1" ||
      /^127\.\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(host)
    );
  }

  const presets: {
    value: CriticPreset;
    label: MessageKey & `critic.preset.${string}`;
    note: MessageKey & `critic.preset.${string}`;
  }[] = [
    {
      value: "professional",
      label: "critic.preset.professional",
      note: "critic.preset.professionalNote",
    },
    {
      value: "amateur",
      label: "critic.preset.amateur",
      note: "critic.preset.amateurNote",
    },
    {
      value: "beginner",
      label: "critic.preset.beginner",
      note: "critic.preset.beginnerNote",
    },
  ];

  function gigabytes(size: number): string {
    return t("critic.gigabytes", { size: (size / 1e9).toFixed(1) });
  }
</script>

<div class="critic">
  <label class="inline">
    <input
      type="checkbox"
      bind:checked={enabled}
      data-testid="critic-enabled"
    />
    {t("critic.enable")}
  </label>
  <p class="hint muted">
    <T key="critic.enableHint" />
  </p>
  {#if enabled}
    <div class="backends" role="radiogroup" aria-label={t("critic.label")}>
      <label class="inline">
        <input
          type="radio"
          bind:group={backend}
          value="builtin"
          data-testid="critic-builtin"
        />
        <span><T key="critic.builtin" /></span>
      </label>
      <label class="inline">
        <input
          type="radio"
          bind:group={backend}
          value="server"
          data-testid="critic-use-server"
        />
        <span
          >{t("critic.serverBefore")}<a
            href="https://ollama.com"
            target="_blank"
            rel="noreferrer">Ollama</a
          >{t("critic.serverAfter")}</span
        >
      </label>
    </div>
  {/if}
  {#if enabled && backend === "server"}
    <label class="inline">
      {t("critic.server")}

      <input
        type="url"
        class="wide"
        bind:value={server}
        spellcheck="false"
        data-testid="critic-server"
      />
    </label>
    {#if !local}
      <p class="warning" role="note" data-testid="critic-remote">
        {t("critic.remote")}
      </p>
    {/if}
    <label class="inline">
      {t("critic.model")}

      <input
        type="text"
        class="wide"
        list="critic-models"
        bind:value={model}
        spellcheck="false"
        data-testid="critic-model"
      />
      <datalist id="critic-models">
        {#each choices as name (name)}
          <option value={name}></option>
        {/each}
      </datalist>
    </label>
    {#if status && status.suggested.length > 0}
      <ul class="suggested hint muted" data-testid="critic-suggested">
        {#each status.suggested as s (s.name)}
          <li>
            <button
              class="link"
              onclick={() => (model = s.name)}
              title={t("critic.useModel")}>{s.name}</button
            >
            · {gigabytes(s.size)} ·
            <a href={s.license_url} target="_blank" rel="noreferrer"
              >{s.license}</a
            >
            · {s.note}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if enabled}
    <div class="backends" role="radiogroup" aria-label={t("critic.style")}>
      <span class="sub">{t("critic.style")}</span>
      {#each presets as p (p.value)}
        <label class="inline">
          <input
            type="radio"
            bind:group={preset}
            value={p.value}
            data-testid="critic-preset-{p.value}"
          />
          <span><strong>{t(p.label)}</strong>: {t(p.note)}</span>
        </label>
      {/each}
    </div>
    <p class="hint muted" data-testid="critic-preset-hint">
      {t("critic.styleHint")}
    </p>
    <label class="field">
      <span>{t("critic.rubric")}</span>
      <textarea
        rows="6"
        bind:value={rubric}
        placeholder={status?.default_rubric ?? ""}
        data-testid="critic-rubric"></textarea>
    </label>
    {#if rubric !== ""}
      <button
        class="link"
        onclick={() => (rubric = "")}
        data-testid="critic-rubric-default">{t("critic.defaultRubric")}</button
      >
    {/if}
    <p class="hint muted" data-testid="critic-status">
      {#if unsaved}
        {t("critic.saveFirst")}
      {:else if !status}
        {t("settings.ai.checking")}
      {:else if status.problem}
        <span class="problem">{status.problem}</span>
      {:else if status.reachable && status.backend === "builtin"}
        {t("critic.readyBuiltin")}
      {:else if status.reachable}
        {t("critic.ready", { model: status.model })}
      {/if}
      {#if !unsaved}
        <button class="link" onclick={oncheck} data-testid="critic-check"
          >{t("critic.checkAgain")}</button
        >
      {/if}
    </p>
    <BackgroundCritiqueFields
      bind:background
      bind:intensity
      bind:scorePercent
      bind:potentialPercent
      {progress}
      {unsaved}
    />
  {/if}
</div>

<style>
  .critic {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .inline {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
  }

  .wide {
    flex: 1;
    min-width: 0;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.9rem;
  }

  textarea {
    font: inherit;
    font-size: 0.85rem;
    resize: vertical;
  }

  .sub {
    font-size: 0.9rem;
  }

  .hint {
    margin: 0;
    font-size: 0.85rem;
  }

  .backends {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .suggested {
    list-style: none;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .warning {
    margin: 0;
    font-size: 0.85rem;
    color: #e0a03a;
  }

  .problem {
    overflow-wrap: anywhere;
  }

  .link {
    border: none;
    background: none;
    padding: 0;
    color: var(--muted);
    font-size: inherit;
    text-decoration: underline;
    text-underline-offset: 2px;
    align-self: flex-start;
  }

  .link:hover {
    background: none;
    color: var(--fg);
  }
</style>
