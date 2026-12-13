<script lang="ts">
  import { t, type MessageKey } from "../i18n";
  import type { CritiqueView, Fixable, Issue } from "../api";

  interface Props {
    critique: CritiqueView;
  }

  let { critique }: Props = $props();

  const ISSUES = {
    exposure: "critique.issue.exposure",
    focus: "critique.issue.focus",
    composition: "critique.issue.composition",
    noise: "critique.issue.noise",
    colour: "critique.issue.colour",
    horizon: "critique.issue.horizon",
    light: "critique.issue.light",
    timing: "critique.issue.timing",
    other: "critique.issue.other",
    overexposed: "critique.issue.overexposed",
    underexposed: "critique.issue.underexposed",
    missed_focus: "critique.issue.missed_focus",
    motion_blur: "critique.issue.motion_blur",
    subject_placement: "critique.issue.subject_placement",
    subject_cut_off: "critique.issue.subject_cut_off",
    busy_background: "critique.issue.busy_background",
  } as const satisfies Record<Issue, MessageKey>;

  const FIXABLE = {
    not_needed: "critique.fixable.not_needed",
    easy: "critique.fixable.easy",
    needs_skill: "critique.fixable.needs_skill",
    not_fixable: "critique.fixable.not_fixable",
  } as const satisfies Record<Fixable, MessageKey>;

  const reach = $derived(
    critique.potential !== null && critique.potential > critique.rating + 0.4
      ? critique.potential
      : null,
  );
  const hasRaw = $derived(
    critique.fixable !== null || critique.fix_steps.length > 0,
  );
  const hasAdvice = $derived(
    critique.improvements.length > 0 ||
      critique.camera_tips.length > 0 ||
      hasRaw,
  );
</script>

{#if critique.issues.length > 0}
  <ul
    class="tags"
    data-testid="critique-issues"
    aria-label={t("critique.issues")}
  >
    {#each critique.issues as issue (issue)}
      <li>{t(ISSUES[issue])}</li>
    {/each}
  </ul>
{/if}
{#if hasAdvice}
  <details class="advice" data-testid="critique-advice">
    <summary>{t("critique.advice")}</summary>
    {#if critique.improvements.length > 0}
      <h4>{t("critique.improve")}</h4>
      <ul data-testid="critique-improvements">
        {#each critique.improvements as point, i (i)}
          <li>{point}</li>
        {/each}
      </ul>
    {/if}
    {#if critique.camera_tips.length > 0}
      <h4>{t("critique.cameraSettings")}</h4>
      <ul data-testid="critique-camera">
        {#each critique.camera_tips as point, i (i)}
          <li>{point}</li>
        {/each}
      </ul>
    {/if}
    {#if hasRaw}
      <div data-testid="critique-raw">
        <h4>{t("critique.editing")}</h4>
        {#if critique.fixable}
          <p>
            {t(FIXABLE[critique.fixable])}{#if reach !== null}
              <span data-testid="critique-potential"
                >{t("critique.reach", { rating: reach.toFixed(1) })}</span
              >{/if}
          </p>
        {/if}
        {#if critique.fix_steps.length > 0}
          <ul data-testid="critique-fix-steps">
            {#each critique.fix_steps as point, i (i)}
              <li>{point}</li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
  </details>
{/if}

<style>
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    list-style: none;
    margin: 0 0 0.4rem;
    padding: 0;
  }

  .tags li {
    padding: 0.05rem 0.5rem;
    border: 1px solid var(--border, #444);
    border-radius: 999px;
    font-size: 0.75rem;
    color: var(--muted);
  }

  .advice {
    margin: 0 0 0.4rem;
  }

  summary {
    cursor: pointer;
    color: var(--muted);
    font-size: 0.85rem;
  }

  h4 {
    margin: 0.5rem 0 0.2rem;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .advice ul {
    margin: 0;
    padding-left: 1.2rem;
  }

  .advice p {
    margin: 0;
  }
</style>
