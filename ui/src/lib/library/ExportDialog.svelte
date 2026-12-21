<script lang="ts">
  import { T, t, type MessageKey } from "../i18n";
  import * as api from "../api";
  import type { ExportStatus, PhotoQuery } from "../api";
  import PathInput from "../components/PathInput.svelte";

  interface Props {
    /** Photos in the current view (filters applied). */
    view: PhotoQuery;
    viewCount: number;
    /** Ids of the selected photos. */
    selected: number[];
    picks: number;
    /** Photos auto-pick suggests keeping (without a flag). */
    autoPicked?: number;
    /** Photos not rejected. */
    notRejected?: number;
    /** Copying keepers out of a folder culled in place. */
    inFolder?: boolean;
    onclose: () => void;
  }

  let {
    view,
    viewCount,
    selected,
    picks,
    autoPicked = 0,
    notRejected = 0,
    inFolder = false,
    onclose,
  }: Props = $props();

  const STORAGE_KEY = "picturesque.export";
  const NAMING: {
    template: string;
    label: MessageKey & `export.naming.${string}`;
  }[] = [
    { template: "{name}.{ext}", label: "export.naming.original" },
    { template: "{date}_{seq}.{ext}", label: "export.naming.date" },
    { template: "{year}/{date}/{name}.{ext}", label: "export.naming.folders" },
  ];
  const SIZES = [0, 4096, 2048, 1024];

  type Which = "picks" | "keepers" | "kept" | "view" | "selected";
  interface Saved {
    destination: string;
    format: "original" | "jpeg";
    naming: string;
    includeRaw: boolean;
    includeSidecars: boolean;
    maxEdge: number;
    quality: number;
    useCameraJpeg: boolean;
  }

  function load(): Partial<Saved> {
    try {
      return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Saved;
    } catch {
      return {};
    }
  }
  const saved = load();

  // svelte-ignore state_referenced_locally
  let which = $state<Which>(
    selected.length > 0 ? "selected" : inFolder ? "keepers" : "picks",
  );
  let destination = $state(saved.destination ?? "");
  let format = $state<"original" | "jpeg">(saved.format ?? "original");
  let naming = $state(saved.naming ?? "{name}.{ext}");
  let includeRaw = $state(saved.includeRaw ?? true);
  let includeSidecars = $state(saved.includeSidecars ?? true);
  let maxEdge = $state(saved.maxEdge ?? 0);
  let useCameraJpeg = $state(saved.useCameraJpeg ?? true);
  let quality = $state(saved.quality ?? 90);
  let status = $state<ExportStatus | null>(null);
  let error = $state<string | null>(null);

  const count = $derived(
    {
      picks,
      keepers: picks + autoPicked,
      kept: notRejected,
      view: viewCount,
      selected: selected.length,
    }[which],
  );
  const running = $derived(status?.state === "running");

  /** Progress events seen; a command's reply must not undo a newer one. */
  let events = 0;

  $effect(() => {
    return api.onAppEvent((event) => {
      if (event.type === "export_progress") {
        events += 1;
        status = event;
      }
    });
  });

  function query(): PhotoQuery | undefined {
    if (which === "picks") return undefined;
    // Flags and auto-picked photos match either.
    if (which === "keepers") return { flags: ["pick"], auto_picked: true };
    if (which === "kept") return { flags: ["pick", "unflagged"] };
    if (which === "view")
      return { ...view, cursor: undefined, limit: undefined };
    return { photo_ids: selected };
  }

  async function start() {
    error = null;
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          destination,
          format,
          naming,
          includeRaw,
          includeSidecars,
          maxEdge,
          quality,
          useCameraJpeg,
        } satisfies Saved),
      );
    } catch {
      // Remembering the options is a convenience only.
    }
    try {
      const seen = events;
      const started = await api.startExport({
        destination: destination.trim(),
        query: query(),
        format,
        naming,
        include_raw: includeRaw,
        include_sidecars: includeSidecars,
        max_edge: format === "jpeg" && maxEdge > 0 ? maxEdge : undefined,
        quality: format === "jpeg" ? quality : undefined,
        use_camera_jpeg: format === "jpeg" ? useCameraJpeg : undefined,
      });
      // Progress may already have arrived (even the end of a small export).
      if (events === seen) status = started;
    } catch (e) {
      error = api.ApiError.from(e).message;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && !running) {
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
    aria-label={t("export.label")}
    data-testid="export-dialog"
  >
    <h2>{inFolder ? t("export.copyKeepers") : t("export.title")}</h2>
    {#if inFolder && !status}
      <p class="muted hint">
        {t("export.copyHint")}
      </p>
    {/if}
    {#if status && status.state !== "idle"}
      <div class="progress" data-testid="export-status">
        <progress max={status.total || 1} value={status.done}></progress>
        <p>
          {#if status.state === "running"}
            {t("export.running", { done: status.done, total: status.total })}
          {:else if status.state === "cancelled"}
            {t("export.cancelled", { done: status.done, total: status.total })}
          {:else}
            <T
              key="export.done"
              params={{
                photos: t("count.photos", {
                  count: status.done - status.failed.length,
                }),
                files: status.files,
                destination: status.destination ?? "",
              }}
            />
          {/if}
        </p>
        {#if status.failed.length > 0}
          <p class="error-text" data-testid="export-failed">
            {t("export.failed", {
              count: status.failed.length,
              error: status.failed[0]!.error,
            })}
          </p>
        {/if}
        <div class="actions">
          {#if running}
            <button onclick={() => api.cancelExport()}
              >{t("common.cancel")}</button
            >
          {:else}
            <button class="primary" onclick={onclose} data-testid="export-done"
              >{t("common.done")}</button
            >
          {/if}
        </div>
      </div>
    {:else}
      <fieldset>
        <legend class="label">{t("export.photos")}</legend>
        <label class="radio"
          ><input
            type="radio"
            bind:group={which}
            value="keepers"
            data-testid="export-keepers"
          />
          {t("export.keepers", { count: picks + autoPicked })}</label
        >
        <label class="radio"
          ><input type="radio" bind:group={which} value="picks" />
          {t("export.picks", { count: picks })}</label
        >
        <label class="radio"
          ><input
            type="radio"
            bind:group={which}
            value="kept"
            data-testid="export-not-rejected"
          />
          {t("export.notRejected", { count: notRejected })}</label
        >
        <label class="radio"
          ><input type="radio" bind:group={which} value="view" />
          {t("export.view", { count: viewCount })}</label
        >
        <label class="radio"
          ><input
            type="radio"
            bind:group={which}
            value="selected"
            disabled={selected.length === 0}
          />
          {t("export.selected", { count: selected.length })}</label
        >
      </fieldset>
      <div class="field">
        <span class="label">{t("export.folder")}</span>
        <PathInput
          label={t("export.folderInput")}
          bind:value={destination}
          testid="export-destination"
        />
      </div>
      <fieldset>
        <legend class="label">{t("export.files")}</legend>
        <label class="radio"
          ><input type="radio" bind:group={format} value="original" />
          {t("export.originals")}</label
        >
        {#if format === "original"}
          <div class="sub">
            <label class="radio"
              ><input type="checkbox" bind:checked={includeRaw} />
              {t("export.raw")}</label
            >
            <label class="radio"
              ><input type="checkbox" bind:checked={includeSidecars} />
              {t("export.sidecars")}</label
            >
          </div>
        {/if}
        <label class="radio"
          ><input
            type="radio"
            bind:group={format}
            value="jpeg"
            data-testid="export-jpeg"
          />
          {t("export.jpeg")}</label
        >
        {#if format === "jpeg"}
          <div class="sub">
            <label class="radio"
              >{t("export.size")}
              <select bind:value={maxEdge} data-testid="export-size">
                {#each SIZES as size (size)}
                  <option value={size}
                    >{size === 0
                      ? t("export.fullSize")
                      : t("export.px", { size: String(size) })}</option
                  >
                {/each}
              </select></label
            >
            {#if maxEdge === 0}
              <label class="radio"
                ><input
                  type="checkbox"
                  bind:checked={useCameraJpeg}
                  data-testid="export-camera-jpeg"
                />
                {t("export.cameraJpeg")}</label
              >
            {/if}
            <label class="radio"
              >{t("export.quality")}
              <input
                type="number"
                min="1"
                max="100"
                bind:value={quality}
              /></label
            >
          </div>
        {/if}
      </fieldset>
      <div class="field">
        <span class="label">{t("export.names")}</span>
        <select
          value={NAMING.some((n) => n.template === naming) ? naming : ""}
          onchange={(e) => {
            const v = (e.currentTarget as HTMLSelectElement).value;
            if (v) naming = v;
          }}
        >
          {#each NAMING as n (n.template)}
            <option value={n.template}>{t(n.label)}</option>
          {/each}
          <option value="">{t("export.custom")}</option>
        </select>
        <input
          bind:value={naming}
          aria-label={t("export.template")}
          data-testid="export-naming"
        />
      </div>
      {#if error}
        <p class="error-text" role="alert" data-testid="export-error">
          {error}
        </p>
      {/if}
      <div class="actions">
        <button onclick={onclose}>{t("common.cancel")}</button>
        <button
          class="primary"
          onclick={start}
          disabled={count === 0 || !destination.trim()}
          data-testid="export-start"
          >{t("export.go", { photos: t("count.photos", { count }) })}</button
        >
      </div>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: grid;
    place-items: center;
    background: var(--scrim);
  }

  .dialog {
    width: min(34rem, calc(100vw - 2rem));
    max-height: calc(100vh - 2rem);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    background: var(--bg);
  }

  h2 {
    font-size: 1.1rem;
  }

  fieldset {
    border: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }

  .label {
    font-weight: 600;
    font-size: 0.9rem;
    margin-bottom: 0.2rem;
  }

  .radio {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.9rem;
  }

  .sub {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem 1rem;
    margin-left: 1.5rem;
  }

  .sub input[type="number"] {
    width: 4.5rem;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }

  progress {
    width: 100%;
  }
</style>
