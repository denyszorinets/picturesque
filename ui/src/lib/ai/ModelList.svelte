<script lang="ts">
  import { i18n, t } from "../i18n";
  import * as api from "../api";
  import ExternalLink from "../components/ExternalLink.svelte";
  import { formatSize, Models } from "./models.svelte";

  // Stable IDs from the built-in model manifest. Keep unknown models as supplied.
  const labels = new Map(
    Object.entries({
      "clip-image": ["models.clip-image.name", "models.clip-image.purpose"],
      "clip-text": ["models.clip-text.name", "models.clip-text.purpose"],
      faces: ["models.faces.name", "models.faces.purpose"],
      pose: ["models.pose.name", "models.pose.purpose"],
      "critic-qwen3-vl": [
        "models.critic-qwen3-vl.name",
        "models.critic-qwen3-vl.purpose",
      ],
    } as const),
  );

  const models = new Models(api);

  $effect(() => {
    void models.load();
    return api.onAppEvent((event) => models.handle(event));
  });
</script>

<div class="models" data-testid="model-list">
  {#if models.list.length === 0}
    <p class="hint muted">{t("models.none")}</p>
  {/if}
  {#each models.list as model (model.id)}
    {@const label = i18n.language === "en" ? undefined : labels.get(model.id)}
    <div class="model" data-testid="model" data-model-id={model.id}>
      <div class="about">
        <strong>{label ? t(label[0]) : model.name}</strong>
        <span class="muted">{label ? t(label[1]) : model.purpose}</span>
        <span class="meta muted">
          {formatSize(model.size)} ·
          <ExternalLink href={model.license_url}>{model.license}</ExternalLink>
          ·
          <ExternalLink href={model.homepage}>{t("models.source")}</ExternalLink
          >
        </span>
      </div>
      <div class="state" data-testid="model-state" data-state={model.state}>
        {#if model.state === "installed"}
          <span class="ok">{t("models.downloaded")}</span>
          <button class="small" onclick={() => models.remove(model.id)}
            >{t("models.remove")}</button
          >
        {:else if model.state === "downloading"}
          <progress max={model.size} value={model.downloaded}></progress>
          <button class="small" onclick={() => models.cancel(model.id)}
            >{t("common.cancel")}</button
          >
        {:else}
          {#if model.error}
            <span class="error-text" title={model.error}
              >{t("models.failed")}</span
            >
          {/if}
          <button class="small" onclick={() => models.install(model.id)}
            >{model.error ? t("models.retry") : t("models.download")}</button
          >
        {/if}
      </div>
      {#if model.error}
        <p class="error-text detail" data-testid="model-error">
          {model.error}
        </p>
      {/if}
    </div>
  {/each}
  {#if models.error}
    <p class="error-text" role="alert">{models.error}</p>
  {/if}
</div>

<style>
  .models {
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }

  .model {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.3rem 1rem;
    padding: 0.6rem 0.8rem;
    border: 1px solid var(--border);
    border-radius: 8px;
  }

  .about {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    font-size: 0.88rem;
  }

  .meta {
    font-size: 0.8rem;
  }

  .state {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.85rem;
  }

  .ok {
    color: var(--accent);
    font-weight: 600;
  }

  .small {
    padding: 0.2rem 0.6rem;
    font-size: 0.85rem;
  }

  .detail {
    grid-column: 1 / -1;
    margin: 0;
    font-size: 0.8rem;
    overflow-wrap: anywhere;
  }

  .hint {
    margin: 0;
    font-size: 0.85rem;
  }
</style>
