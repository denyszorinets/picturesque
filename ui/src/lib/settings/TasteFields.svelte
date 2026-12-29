<script lang="ts">
  import { t } from "../i18n";
  import type { TasteStatus } from "../api";
  import { validPercent } from "./percent";

  interface Props {
    /** Share of the personal taste score in the aesthetic score, in percent. */
    percent: number | null;
    /** Learn from every folder and the library, not only the open one. */
    shared: boolean;
    /** `null` while unknown. */
    taste: TasteStatus | null;
  }

  let { percent = $bindable(), shared = $bindable(), taste }: Props = $props();
</script>

<label class="inline">
  <span class="label">{t("settings.taste.label")}</span>
  <input
    type="number"
    min="0"
    max="100"
    step="10"
    bind:value={percent}
    data-testid="taste-weight"
  />
  {t("settings.taste.ofAesthetic")}
</label>
{#if !validPercent(percent)}
  <p class="hint error-text" data-testid="taste-weight-error">
    {t("settings.taste.invalid")}
  </p>
{/if}
<p class="hint muted">
  {t("settings.taste.hint")}
</p>
<label class="inline">
  <input type="checkbox" bind:checked={shared} data-testid="taste-shared" />
  {t("settings.taste.shared")}
</label>
<p class="hint muted">
  {t("settings.taste.sharedHint")}
</p>
{#if taste}
  <p class="hint muted" data-testid="taste-status">
    {#if taste.learned && taste.agreement !== null}
      {t("settings.taste.learned", {
        picks: t("settings.taste.picks", { count: taste.picks }),
        rejects: t("settings.taste.rejects", { count: taste.rejects }),
        percent: Math.round(taste.agreement * 100),
      })}
    {:else}
      {t("settings.taste.needs", {
        needed: taste.needed,
        picks: t("settings.taste.picks", { count: taste.picks }),
        rejects: t("settings.taste.rejects", { count: taste.rejects }),
      })}
    {/if}
  </p>
{/if}

<style>
  .inline:lang(zh-Hans) {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
  }

  .label:lang(zh-Hans) {
    font-weight: 600;
  }
</style>
