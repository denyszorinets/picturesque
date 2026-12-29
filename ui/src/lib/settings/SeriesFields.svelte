<script lang="ts">
  import { T, t, type MessageKey } from "../i18n";
  const WEIGHT_LABELS = {
    sharpness: "settings.series.weight.sharpness",
    exposure: "settings.series.weight.exposure",
    noise: "settings.series.weight.noise",
    aesthetic: "settings.series.weight.aesthetic",
  } as const satisfies Record<string, MessageKey>;

  /** Weights of the scores when choosing the best photo of a series. */
  type RankWeights = Record<keyof typeof WEIGHT_LABELS, number>;

  interface Props {
    /** Longest pause between shots of a series, in seconds. */
    maxGap: number;
    /** Similarity limit, in bits of the perceptual hash. */
    maxDistance: number;
    /** Moving this far (metres) starts a new series. */
    gpsJump: number;
    /** Same pose within this many degrees of joint angle. */
    poseDeg: number;
    /** Same view angle within this many degrees of head turn. */
    viewDeg: number;
    weights: RankWeights;
    autoPick: boolean;
    /** Minimum quality of an auto-pick, in percent. */
    autoPickPercent: number;
    /** Suggest rejecting photos clearly worse than their series' best. */
    suggestRejects: boolean;
  }

  let {
    maxGap = $bindable(),
    maxDistance = $bindable(),
    gpsJump = $bindable(),
    poseDeg = $bindable(),
    viewDeg = $bindable(),
    weights = $bindable(),
    autoPick = $bindable(),
    autoPickPercent = $bindable(),
    suggestRejects = $bindable(),
  }: Props = $props();
</script>

<fieldset class="field series">
  <legend class="label">{t("settings.series.title")}</legend>
  <label class="inline threshold">
    {t("settings.series.maxGap")}
    <input
      type="number"
      min="1"
      max="86400"
      bind:value={maxGap}
      data-testid="series-max-gap"
    />
    {t("settings.series.seconds")}
  </label>
  <label class="inline threshold">
    {t("settings.series.maxDistance")}
    <input
      type="number"
      min="0"
      max="32"
      bind:value={maxDistance}
      data-testid="series-max-distance"
    />
    {t("settings.series.bits")}
  </label>
  <label class="inline threshold">
    {t("settings.series.gpsJump")}
    <input
      type="number"
      min="10"
      max="100000"
      bind:value={gpsJump}
      data-testid="series-gps-jump"
    />
    {t("settings.series.metres")}
  </label>
  <label class="inline threshold">
    {t("settings.series.pose")}
    <input
      type="number"
      min="1"
      max="90"
      bind:value={poseDeg}
      data-testid="series-pose-deg"
    />
    {t("settings.series.poseUnit")}
  </label>
  <label class="inline threshold">
    {t("settings.series.view")}
    <input
      type="number"
      min="1"
      max="90"
      bind:value={viewDeg}
      data-testid="series-view-deg"
    />
    {t("settings.series.viewUnit")}
  </label>
  <p class="hint muted">
    {t("settings.series.hint")}
  </p>
  <span class="label">{t("settings.series.best")}</span>
  <div class="weights">
    {#each ["sharpness", "exposure", "noise", "aesthetic"] as const as key (key)}
      <label class="inline">
        {t(WEIGHT_LABELS[key])}
        <input
          type="number"
          min="0"
          step="0.1"
          bind:value={weights[key]}
          data-testid={`ranking-${key}`}
        />
      </label>
    {/each}
  </div>
  <p class="hint muted">
    {t("settings.series.weightsHint")}
  </p>
  <span class="label">{t("settings.series.autoPick")}</span>
  <label class="inline">
    <input
      type="checkbox"
      bind:checked={autoPick}
      data-testid="auto-pick-enabled"
    />
    {t("settings.series.autoPickAtLeast")}
    <input
      type="number"
      min="0"
      max="100"
      step="5"
      bind:value={autoPickPercent}
      disabled={!autoPick}
      data-testid="auto-pick-quality"
    />
    {t("settings.series.percent")}
  </label>
  <p class="hint muted">
    <T key="settings.series.autoPickHint" />
  </p>
  <label class="inline">
    <input
      type="checkbox"
      bind:checked={suggestRejects}
      data-testid="suggest-rejects"
    />
    {t("settings.series.suggestRejects")}
  </label>
  <p class="hint muted">
    <T key="settings.series.suggestRejectsHint" />
  </p>
</fieldset>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .series {
    border: none;
    margin: 0;
    padding: 0;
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

  .threshold:lang(zh-Hans) {
    display: grid;
    grid-template-columns: 8em 5rem 1fr;
  }

  .series > span.label:lang(zh-Hans) {
    margin-top: 0.6rem;
  }

  .inline input[type="number"] {
    width: 5rem;
  }

  .weights {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
  }
</style>
