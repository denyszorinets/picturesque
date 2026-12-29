<script lang="ts">
  import { t } from "../i18n";
  import type { BackgroundCritiqueStatus, CriticIntensity } from "../api";
  import { formatTimeLeft } from "./duration";
  import { validPercent } from "../settings/percent";

  interface Props {
    background: boolean;
    intensity: CriticIntensity;
    /** Share of critiques in the aesthetic score, in percent. */
    scorePercent: number | null;
    /** Share of a RAW file's potential in its critique rating, in percent. */
    potentialPercent: number | null;
    /** `null` while unknown. */
    progress: BackgroundCritiqueStatus | null;
    /** Whether the critic fields differ from the saved settings. */
    unsaved: boolean;
  }

  let {
    background = $bindable(),
    intensity = $bindable(),
    scorePercent = $bindable(),
    potentialPercent = $bindable(),
    progress,
    unsaved,
  }: Props = $props();

  const INTENSITIES: {
    id: CriticIntensity;
    label: "background.gentle" | "background.whenIdle" | "background.full";
  }[] = [
    {
      id: "gentle",
      label: "background.gentle",
    },
    {
      id: "when_idle",
      label: "background.whenIdle",
    },
    { id: "full", label: "background.full" },
  ];

  const done = $derived(
    progress !== null && progress.missing === 0 && progress.stale === 0,
  );
</script>

<div class="background">
  <label class="inline">
    <input
      type="checkbox"
      bind:checked={background}
      data-testid="critic-background"
    />
    {t("background.enable")}
  </label>
  <p class="hint muted">
    {t("background.hint")}
  </p>
  {#if background}
    <label class="inline">
      {t("background.intensity")}

      <select bind:value={intensity} data-testid="critic-intensity">
        {#each INTENSITIES as option (option.id)}
          <option value={option.id}>{t(option.label)}</option>
        {/each}
      </select>
    </label>
  {/if}
  <label class="inline">
    {t("background.scoreWeight")}

    <input
      type="number"
      min="0"
      max="100"
      step="5"
      bind:value={scorePercent}
      data-testid="critic-score-weight"
    />
    {t("background.ofAesthetic")}
  </label>
  {#if !validPercent(scorePercent)}
    <p class="hint error-text" data-testid="critic-score-weight-error">
      {t("settings.taste.invalid")}
    </p>
  {/if}
  <p class="hint muted">
    {t("background.scoreHint")}
  </p>
  <label class="inline">
    {t("background.potentialWeight")}

    <input
      type="number"
      min="0"
      max="100"
      step="5"
      bind:value={potentialPercent}
      data-testid="critic-potential-weight"
    />
    {t("background.ofCritique")}
  </label>
  {#if !validPercent(potentialPercent)}
    <p class="hint error-text" data-testid="critic-potential-weight-error">
      {t("settings.taste.invalid")}
    </p>
  {/if}
  <p class="hint muted">
    {t("background.potentialHint")}
  </p>
  {#if background}
    <p class="hint muted" data-testid="critic-progress">
      {#if unsaved}
        {t("critic.saveFirst")}
      {:else if progress && progress.enabled}
        {t("background.progress", {
          done: progress.critiqued,
          total: progress.total,
        })}
        {#if progress.stale > 0}
          {t("background.stale", { count: progress.stale })}
        {/if}
        {#if progress.seconds_left !== null && !done}
          {t("background.left", {
            time: formatTimeLeft(progress.seconds_left),
          })}
        {/if}
        {#if done}
          {t("background.done")}
        {:else if progress.paused}
          {t("background.paused", { reason: progress.paused })}
        {:else if progress.running}
          {t("background.running")}
        {/if}
      {/if}
    </p>
  {/if}
</div>

<style>
  .background {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .inline {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
    flex-wrap: wrap;
  }

  input[type="number"] {
    width: 4.5rem;
  }

  .inline:lang(zh-Hans):has(input[type="number"]) {
    display: grid;
    grid-template-columns: 10em 4.5rem 1fr;
  }

  .hint {
    margin: 0;
    font-size: 0.85rem;
  }
</style>
