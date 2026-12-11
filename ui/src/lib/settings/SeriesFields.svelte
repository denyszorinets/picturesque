<script lang="ts">
  const WEIGHT_LABELS = {
    sharpness: "Sharpness",
    exposure: "Exposure",
    noise: "Low noise",
    aesthetic: "Aesthetic",
  } as const;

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
  <legend class="label">Series</legend>
  <label class="inline">
    Longest pause between shots of a series
    <input
      type="number"
      min="1"
      max="86400"
      bind:value={maxGap}
      data-testid="series-max-gap"
    />
    seconds
  </label>
  <label class="inline">
    Similarity limit
    <input
      type="number"
      min="0"
      max="32"
      bind:value={maxDistance}
      data-testid="series-max-distance"
    />
    bits (lower is stricter)
  </label>
  <label class="inline">
    Moving this far starts a new series
    <input
      type="number"
      min="10"
      max="100000"
      bind:value={gpsJump}
      data-testid="series-gps-jump"
    />
    metres
  </label>
  <label class="inline">
    Same pose within
    <input
      type="number"
      min="1"
      max="90"
      bind:value={poseDeg}
      data-testid="series-pose-deg"
    />
    degrees of joint angle
  </label>
  <label class="inline">
    Same view angle within
    <input
      type="number"
      min="1"
      max="90"
      bind:value={viewDeg}
      data-testid="series-view-deg"
    />
    degrees of head turn
  </label>
  <p class="hint muted">
    Photos taken at one spot within this pause form a series, split by pose,
    view angle and camera settings.
  </p>
  <span class="label">Best photo of a series</span>
  <div class="weights">
    {#each ["sharpness", "exposure", "noise", "aesthetic"] as const as key (key)}
      <label class="inline">
        {WEIGHT_LABELS[key]}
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
    How much each score counts when choosing the best photo; only the ratios
    matter.
  </p>
  <span class="label">Auto-pick</span>
  <label class="inline">
    <input
      type="checkbox"
      bind:checked={autoPick}
      data-testid="auto-pick-enabled"
    />
    Mark keepers with quality of at least
    <input
      type="number"
      min="0"
      max="100"
      step="5"
      bind:value={autoPickPercent}
      disabled={!autoPick}
      data-testid="auto-pick-quality"
    />
    %
  </label>
  <p class="hint muted">
    The best photo of each series (or a photo in none) with nobody's eyes closed
    is shown as <em>Auto-picked</em> until you pick or reject it. It is only a suggestion:
    it is not written to sidecars or exported as a pick.
  </p>
  <label class="inline">
    <input
      type="checkbox"
      bind:checked={suggestRejects}
      data-testid="suggest-rejects"
    />
    Suggest rejects
  </label>
  <p class="hint muted">
    Marks photos of a series that are much blurrier than its best photo, or
    nearly the same and scored lower, with <em>Reject?</em>. Press A to reject
    them; nothing changes until you do.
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

  .inline input {
    width: 5rem;
  }

  .weights {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
  }
</style>
