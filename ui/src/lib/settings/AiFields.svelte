<script lang="ts">
  import { t } from "../i18n";
  import type { AiStatus, Provider, ProviderChoice } from "../api";
  import ModelList from "../ai/ModelList.svelte";

  interface Props {
    /** Where models run; `auto` lets the app choose. */
    provider: ProviderChoice;
    /** Find people and poses (needs the pose model). */
    detectPoses: boolean;
    /** Where models really run; `null` while unknown. */
    ai: AiStatus | null;
  }

  let {
    provider = $bindable(),
    detectPoses = $bindable(),
    ai,
  }: Props = $props();

  const PROVIDER_LABELS: Record<Provider, string> = {
    cpu: "CPU",
    directml: "DirectML",
    coreml: "Core ML",
    webgpu: "WebGPU",
  };
  const providers = $derived<Provider[]>(ai?.available ?? ["cpu"]);
</script>

<div class="field">
  <label class="label" for="ai-provider">{t("settings.ai.acceleration")}</label>
  <select id="ai-provider" bind:value={provider} data-testid="ai-provider">
    <option value="auto">{t("settings.ai.automatic")}</option>
    {#each providers as p (p)}
      <option value={p}
        >{p === "cpu" ? t("settings.ai.cpuOnly") : PROVIDER_LABELS[p]}</option
      >
    {/each}
  </select>
  {#if ai}
    <p class="hint muted" data-testid="ai-status">
      {#if ai.provider}
        {t("settings.ai.runsOn", { provider: PROVIDER_LABELS[ai.provider] })}
      {:else}
        {t("settings.ai.notWorking")}
      {/if}
      {#if ai.problem}
        <span class="problem" title={ai.problem}>{ai.problem}</span>
      {/if}
    </p>
  {:else}
    <p class="hint muted">{t("settings.ai.checking")}</p>
  {/if}
</div>

<div class="field">
  <label class="inline">
    <input type="checkbox" bind:checked={detectPoses} data-testid="ai-pose" />
    {t("settings.ai.poses")}
  </label>
  <p class="hint muted">
    {t("settings.ai.posesHint")}
  </p>
</div>

<div class="field">
  <span class="label">{t("settings.ai.models")}</span>
  <p class="hint muted">
    {t("settings.ai.modelsHint")}
  </p>
  <ModelList />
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

  .problem {
    display: block;
    margin-top: 0.2rem;
    overflow-wrap: anywhere;
  }

  .inline {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
  }
</style>
