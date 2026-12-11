<script lang="ts">
  import { i18n, t, type MessageKey } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import { logLine } from "./log";
  import type {
    BackgroundCritiqueStatus,
    JobFilter,
    DeleteAfterImport,
    ImportSource,
    LogLevel,
    OriginalsChoice,
  } from "../api";
  import PathInput from "../components/PathInput.svelte";
  import CritiqueCard from "./CritiqueCard.svelte";
  import ImmediateDeleteConfirm from "./ImmediateDeleteConfirm.svelte";
  import OriginalsOffers from "./OriginalsOffers.svelte";
  import {
    STEP_LABELS,
    steps,
    type Pipeline,
    type Step,
  } from "./pipeline.svelte";

  interface Props {
    pipeline: Pipeline;
    /** Background critique progress; `null` until known. */
    critique?: BackgroundCritiqueStatus | null;
    /** Whether the view is on screen; it reloads only then. */
    visible: boolean;
    /** Whether a library folder is set; importing waits for one. */
    hasLibrary: boolean;
    /** Whether a folder is culled in place: it is the only folder. */
    inFolder?: boolean;
    onsettings?: () => void;
    /** Opens the setup wizard. */
    onsetup?: () => void;
  }

  let {
    pipeline,
    critique = null,
    visible,
    hasLibrary,
    inFolder = false,
    onsettings,
    onsetup,
  }: Props = $props();
  let draft = $state("");
  let draftOriginals = $state<OriginalsChoice>("default");

  /** A folder's own choice about deleting originals, as a select value. */
  function choiceOf(value: DeleteAfterImport | null): OriginalsChoice {
    return value ?? "default";
  }

  /**
   * Deleting right after importing waits for the user to confirm. The
   * select shows the pick meanwhile (a folder's id, or "new") and goes back
   * to the saved value when it is cancelled.
   */
  let confirming = $state<
    { kind: "source"; id: number; path: string } | { kind: "new" } | null
  >(null);
  let previousNew: OriginalsChoice = "default";

  function chooseForSource(choice: OriginalsChoice, source: ImportSource) {
    if (choice === "immediately")
      confirming = { kind: "source", id: source.id, path: source.path };
    else void pipeline.setDeleteOriginals(source.id, choice);
  }

  function chooseForNew(choice: OriginalsChoice) {
    previousNew = draftOriginals;
    draftOriginals = choice;
    if (choice === "immediately") confirming = { kind: "new" };
  }

  /** What a folder's select shows: the pick waiting for confirmation. */
  function shownFor(source: ImportSource): OriginalsChoice {
    return confirming?.kind === "source" && confirming.id === source.id
      ? "immediately"
      : choiceOf(source.delete_originals);
  }

  function confirmed() {
    const what = confirming;
    confirming = null;
    if (what?.kind === "source")
      void pipeline.setDeleteOriginals(what.id, "immediately");
  }

  function cancelled() {
    if (confirming?.kind === "new") draftOriginals = previousNew;
    confirming = null;
  }

  /** How often the view reloads while visible. */
  const REFRESH_MS = 1500;

  $effect(() => {
    if (!visible) return;
    void pipeline.refresh();
    const timer = setInterval(() => void pipeline.refresh(), REFRESH_MS);
    return () => clearInterval(timer);
  });

  async function add(path: string) {
    if (await pipeline.addSource(path, true, draftOriginals)) draft = "";
  }

  const status = $derived(pipeline.status);
  const filters = $derived<
    {
      id: JobFilter;
      label: MessageKey & `activity.filter.${string}`;
      count?: number;
    }[]
  >([
    { id: "all", label: "activity.filter.all" },
    { id: "active", label: "activity.filter.active", count: status?.queued },
    {
      id: "imported",
      label: "activity.filter.imported",
      count: status?.imported,
    },
    {
      id: "duplicate",
      label: "activity.filter.duplicate",
      count: status?.duplicates,
    },
    { id: "failed", label: "activity.filter.failed", count: status?.failed },
  ]);
  const LEVELS: {
    id: LogLevel;
    label: MessageKey & `activity.level.${string}`;
  }[] = [
    { id: "info", label: "activity.level.info" },
    { id: "warn", label: "activity.level.warn" },
    { id: "error", label: "activity.level.error" },
  ];
  const STATE_TEXT = {
    done: "activity.state.done",
    active: "activity.state.active",
    pending: "activity.state.pending",
    skipped: "activity.state.skipped",
    failed: "activity.state.failed",
  } as const satisfies Record<string, MessageKey>;

  function stepTitle(step: Step): string {
    const state = t(STATE_TEXT[step.state]);
    return step.detail
      ? t("activity.stepStateDetail", {
          step: step.label,
          state,
          detail: step.detail,
        })
      : t("activity.stepState", { step: step.label, state });
  }

  function time(iso: string | null): string {
    if (!iso) return "";
    const at = new Date(iso);
    if (Number.isNaN(at.getTime())) return iso;
    const today = new Date().toDateString() === at.toDateString();
    return today
      ? at.toLocaleTimeString(i18n.language)
      : `${at.toLocaleDateString(i18n.language)} ${at.toLocaleTimeString(i18n.language)}`;
  }

  function outcome(job: (typeof pipeline.jobs)[number]): string {
    switch (job.stage) {
      case "queued":
        return t("activity.outcome.queued");
      case "reading":
        return t("activity.outcome.reading");
      case "copying":
        return t("activity.outcome.copying");
      case "imported":
        return t("activity.outcome.imported");
      case "duplicate":
        return job.error ?? t("activity.outcome.duplicate");
      case "failed":
        return job.error ?? t("activity.outcome.failed");
    }
  }
</script>

<div class="activity">
  <section class="card sources" aria-labelledby="sources-title">
    <div class="heading">
      <h2 id="sources-title">
        {inFolder ? t("activity.folder") : t("activity.importFolders")}
      </h2>
      {#if pipeline.sources.length > 0}
        <button
          class="small"
          onclick={() => pipeline.scan()}
          disabled={status?.scanning}
          data-testid="scan-all">{t("activity.checkNow")}</button
        >
      {/if}
    </div>
    {#if inFolder}
      <p class="muted hint" data-testid="in-place-hint">
        {t("activity.inPlaceHint")}
      </p>
    {:else}
      <p class="muted hint">
        {t("activity.importHint")}
      </p>
    {/if}

    {#if !hasLibrary}
      <div class="notice" data-testid="needs-library">
        <p>
          {t("activity.needsLibrary")}
        </p>
        <button class="primary" onclick={() => onsetup?.()}
          >{t("activity.setUp")}</button
        >
        <button class="link" onclick={() => onsettings?.()}
          >{t("activity.orSettings")}</button
        >
      </div>
    {:else if status?.paused}
      <p class="notice" data-testid="paused">
        {t("activity.paused", { reason: status.paused })}
      </p>
    {/if}

    {#if pipeline.sources.length > 0}
      <ul class="source-list" data-testid="sources">
        {#each pipeline.sources as source (source.id)}
          <li>
            <div class="source-main">
              <code>{source.path}</code>
              {#if source.scan_error}
                <span class="error-text small-text">{source.scan_error}</span>
              {:else if source.scanned_at}
                <span class="muted small-text"
                  >{t("activity.checked", {
                    time: time(source.scanned_at),
                  })}</span
                >
              {:else}
                <span class="muted small-text">{t("activity.notChecked")}</span>
              {/if}
            </div>
            <label class="watch" title={t("activity.watchTitle")}>
              <input
                type="checkbox"
                checked={source.watch}
                onchange={(e) =>
                  pipeline.setWatch(source.id, e.currentTarget.checked)}
                data-testid="source-watch"
              />
              {t("activity.watch")}
            </label>
            {#if !inFolder}
              <select
                class="originals"
                value={shownFor(source)}
                onchange={(e) =>
                  chooseForSource(
                    e.currentTarget.value as OriginalsChoice,
                    source,
                  )}
                aria-label={t("activity.originalsIn", { path: source.path })}
                title={t("activity.originalsTitle")}
                data-testid="source-originals"
              >
                <option value="default"
                  >{t("activity.originals.default")}</option
                >
                <option value="never">{t("activity.originals.never")}</option>
                <option value="ask">{t("activity.originals.ask")}</option>
                <option value="immediately"
                  >{t("activity.originals.immediately")}</option
                >
              </select>
            {/if}
            <button
              class="small"
              onclick={() => pipeline.scan(source.id)}
              aria-label={t("activity.checkPath", { path: source.path })}
              >{t("activity.check")}</button
            >
            {#if !inFolder}<button
                class="remove"
                onclick={() => pipeline.removeSource(source.id)}
                aria-label={t("activity.removePath", { path: source.path })}
                title={t("activity.removeTitle")}><Icon name="x-mark" /></button
              >{/if}
          </li>
        {/each}
      </ul>
    {/if}

    {#if !inFolder}<OriginalsOffers
        {visible}
        revision={`${pipeline.status?.imported}-${pipeline.status?.queued}-${pipeline.status?.duplicates}`}
      />{/if}

    {#if !inFolder}<div class="add">
        <PathInput
          label={t("activity.folderToImport")}
          bind:value={draft}
          multiple
          onpick={(paths) => paths.forEach((p) => void add(p))}
          onsubmit={(p) => void add(p)}
          testid="source-path"
        />
        <select
          class="originals"
          value={draftOriginals}
          onchange={(e) =>
            chooseForNew(e.currentTarget.value as OriginalsChoice)}
          aria-label={t("activity.originalsNew")}
          data-testid="add-source-originals"
        >
          <option value="default">{t("activity.originals.default")}</option>
          <option value="never">{t("activity.originals.never")}</option>
          <option value="ask">{t("activity.originals.ask")}</option>
          <option value="immediately"
            >{t("activity.originals.immediately")}</option
          >
        </select>
        <button
          class="primary"
          onclick={() => add(draft)}
          disabled={!draft.trim()}
          data-testid="add-source">{t("activity.addFolder")}</button
        >
      </div>{/if}
    {#if pipeline.error}
      <p class="error-text" role="alert" data-testid="activity-error">
        {pipeline.error}
      </p>
    {/if}
  </section>

  <div class="critique-area">
    <CritiqueCard status={critique} {onsettings} />
  </div>

  <section class="card photos" aria-labelledby="photos-title">
    <div class="heading">
      <h2 id="photos-title">{t("activity.photos")}</h2>
      {#if status?.active}
        <span class="current" data-testid="current-photo">
          <span class="spinner" aria-hidden="true"></span>
          {status.active.stage === "reading"
            ? t("activity.reading", { file: status.active.file_name })
            : t("activity.copying", { file: status.active.file_name })}
        </span>
      {:else if status?.scanning}
        <span class="current">
          <span class="spinner" aria-hidden="true"></span>
          {t("activity.looking")}
        </span>
      {/if}
    </div>

    <div class="toolbar">
      <div class="filters" role="group" aria-label={t("activity.showPhotos")}>
        {#each filters as f (f.id)}
          <button
            class="small"
            aria-pressed={pipeline.filter === f.id}
            onclick={() => pipeline.setFilter(f.id)}
            data-testid={`filter-${f.id}`}
          >
            {t(f.label)}{#if f.count !== undefined}<span class="count"
                >{f.count}</span
              >{/if}
          </button>
        {/each}
      </div>
      {#if (status?.failed ?? 0) > 0}
        <button
          class="small"
          onclick={() => pipeline.retry()}
          data-testid="retry-failed">{t("activity.retryFailed")}</button
        >
      {/if}
    </div>

    {#if pipeline.jobs.length === 0}
      <p class="muted empty" data-testid="no-jobs">
        {pipeline.sources.length === 0
          ? t("activity.addToStart")
          : t("activity.noPhotos")}
      </p>
    {:else}
      <div class="table-wrap">
        <table data-testid="jobs">
          <thead>
            <tr>
              <th scope="col">{t("activity.photo")}</th>
              {#each STEP_LABELS as label (label)}
                <th scope="col" class="step-head"><span>{t(label)}</span></th>
              {/each}
              <th scope="col">{t("activity.status")}</th>
            </tr>
          </thead>
          <tbody>
            {#each pipeline.jobs as job (job.id)}
              <tr data-stage={job.stage} data-testid="job">
                <td class="name" title={job.source_path}>
                  <span class="file">{job.file_name}</span>
                  {#if job.files.length > 1}
                    <span class="muted small-text extra"
                      >+{job.files
                        .filter((f) => f !== job.file_name)
                        .join(", ")}</span
                    >
                  {/if}
                </td>
                {#each steps(job) as step (step.label)}
                  <td class="step" title={stepTitle(step)}>
                    <span
                      class={`dot ${step.state}`}
                      role="img"
                      aria-label={t("activity.stepState", {
                        step: step.label,
                        state: t(STATE_TEXT[step.state]),
                      })}
                    ></span>
                  </td>
                {/each}
                <td
                  class="outcome"
                  class:error-text={job.stage === "failed"}
                  data-testid="job-outcome"
                >
                  {outcome(job)}
                  <span class="muted small-text">{time(job.updated_at)}</span>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if !pipeline.jobsComplete}
        <button class="small more" onclick={() => pipeline.moreJobs()}
          >{t("activity.showMore")}</button
        >
      {/if}
    {/if}
  </section>

  <section class="card log" aria-labelledby="log-title">
    <div class="heading">
      <h2 id="log-title">{t("activity.log")}</h2>
      <select
        aria-label={t("activity.logLevel")}
        value={pipeline.logLevel}
        onchange={(e) =>
          pipeline.setLogLevel(e.currentTarget.value as LogLevel)}
        data-testid="log-level"
      >
        {#each LEVELS as level (level.id)}
          <option value={level.id}>{t(level.label)}</option>
        {/each}
      </select>
    </div>
    {#if pipeline.log.length === 0}
      <p class="muted empty">{t("activity.nothingYet")}</p>
    {:else}
      <ol class="entries" data-testid="log">
        {#each pipeline.log as entry (entry.id)}
          {@const line = logLine(entry.message)}
          <li class={entry.level}>
            <time datetime={entry.at}>{time(entry.at)}</time>
            <span class="subject" class:plain={!line.subject}>
              {#if entry.level !== "info"}
                <Icon
                  name={entry.level === "error"
                    ? "x-circle"
                    : "exclamation-triangle"}
                  label={entry.level === "error"
                    ? t("activity.error")
                    : t("activity.warning")}
                />
              {/if}
              <span
                >{#if line.subject}{line.subject}<span class="visually-hidden"
                    >:&#32;</span
                  >{:else}{#each line.detail as part, i (i)}<span class="seg"
                      >{part}</span
                    ><wbr />{/each}{/if}</span
              >
            </span>
            {#if line.subject}
              <span class="detail"
                >{#each line.detail as part, i (i)}<span class="seg"
                    >{part}</span
                  ><wbr />{/each}</span
              >
            {/if}
          </li>
        {/each}
      </ol>
      {#if !pipeline.logComplete}
        <button class="small more" onclick={() => pipeline.moreLog()}
          >{t("activity.showOlder")}</button
        >
      {/if}
    {/if}
  </section>
</div>

{#if confirming}
  <ImmediateDeleteConfirm
    scope={confirming.kind === "source" ? confirming.path : null}
    onconfirm={confirmed}
    oncancel={cancelled}
  />
{/if}

<style>
  .activity {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(18rem, 26rem);
    grid-template-areas:
      "sources log"
      "critique log"
      "photos log";
    grid-template-rows: auto auto 1fr;
    gap: 1rem;
    align-items: start;
  }

  .sources {
    grid-area: sources;
  }

  .critique-area {
    grid-area: critique;
  }

  .photos {
    grid-area: photos;
  }

  .log {
    grid-area: log;
    position: sticky;
    top: 0;
    max-height: calc(100vh - 6rem);
    display: flex;
    flex-direction: column;
  }

  @media (max-width: 1100px) {
    .activity {
      grid-template-columns: minmax(0, 1fr);
      grid-template-areas: "sources" "critique" "photos" "log";
    }

    .log {
      position: static;
      max-height: 28rem;
    }
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
    min-width: 0;
  }

  .heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.8rem;
  }

  h2 {
    font-size: 1.05rem;
  }

  p {
    margin: 0;
  }

  .hint,
  .small-text {
    font-size: 0.82rem;
  }

  button.small {
    padding: 0.25rem 0.65rem;
    font-size: 0.85rem;
  }

  button.link {
    border: none;
    background: none;
    padding: 0;
    color: var(--accent);
    text-decoration: underline;
  }

  .notice {
    padding: 0.5rem 0.7rem;
    border-radius: 8px;
    background: color-mix(in srgb, var(--warn) 15%, transparent);
    font-size: 0.9rem;
  }

  div.notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.8rem;
  }

  div.notice p {
    flex-basis: 100%;
    margin: 0;
  }

  .source-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }

  .source-list li {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.45rem 0.6rem;
    background: var(--surface-2);
    border-radius: 8px;
  }

  .source-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    overflow-wrap: anywhere;
  }

  .originals {
    max-width: 14rem;
    font-size: 0.85rem;
  }

  .watch {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    font-size: 0.85rem;
    white-space: nowrap;
  }

  .remove {
    border: none;
    background: none;
    padding: 0.1rem 0.4rem;
    color: var(--muted);
  }

  .add {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .add :global(.path-input) {
    flex: 1;
  }

  .current {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    color: var(--muted);
    font-size: 0.85rem;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .spinner {
    flex: none;
    width: 0.8rem;
    height: 0.8rem;
    border-radius: 50%;
    border: 2px solid var(--border);
    border-top-color: var(--info);
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }

  .filters button[aria-pressed="true"] {
    background: var(--surface-2);
    border-color: var(--muted);
    font-weight: 600;
  }

  .count {
    margin-left: 0.35rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }

  .empty {
    padding: 1rem 0;
    text-align: center;
  }

  .table-wrap {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.88rem;
  }

  th {
    text-align: left;
    font-weight: 600;
    color: var(--muted);
    font-size: 0.78rem;
    padding: 0.3rem 0.4rem;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;
  }

  th.step-head {
    text-align: center;
    width: 4.2rem;
  }

  td {
    padding: 0.35rem 0.4rem;
    border-bottom: 1px solid var(--border);
    vertical-align: middle;
  }

  td.name {
    min-width: 13rem;
    overflow-wrap: anywhere;
  }

  td.name .extra {
    display: block;
  }

  .file {
    font-weight: 600;
  }

  td.step {
    text-align: center;
  }

  td.outcome {
    min-width: 11rem;
    overflow-wrap: anywhere;
  }

  td.outcome .small-text {
    display: block;
  }

  .dot {
    display: inline-block;
    width: 0.75rem;
    height: 0.75rem;
    border-radius: 50%;
    border: 2px solid var(--border);
  }

  .dot.done {
    background: var(--accent);
    border-color: var(--accent);
  }

  .dot.active {
    border-color: var(--info);
    background: color-mix(in srgb, var(--info) 35%, transparent);
    animation: pulse 1.2s ease-in-out infinite;
  }

  .dot.failed {
    background: var(--danger);
    border-color: var(--danger);
  }

  .dot.skipped {
    border-style: dashed;
    opacity: 0.5;
  }

  @keyframes pulse {
    50% {
      opacity: 0.4;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .dot.active,
    .spinner {
      animation: none;
    }
  }

  .more {
    align-self: center;
  }

  .entries {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    font-size: 0.84rem;
    display: flex;
    flex-direction: column;
  }

  /* The file and time on top, what happened (with its path) below. */
  .entries li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas:
      "subject time"
      "detail detail";
    gap: 0.1rem 0.6rem;
    padding: 0.45rem 0.4rem 0.45rem 0.6rem;
    border-left: 3px solid transparent;
    border-bottom: 1px solid var(--border);
  }

  .entries li:hover {
    background: var(--hover);
  }

  .entries li.warn {
    border-left-color: var(--warn);
  }

  .entries li.error {
    border-left-color: var(--danger);
  }

  .entries li.warn .subject {
    color: var(--warn);
  }

  .entries li.error .subject {
    color: var(--danger);
  }

  .entries time {
    grid-area: time;
    color: var(--muted);
    font-size: 0.78rem;
    white-space: nowrap;
  }

  .subject {
    grid-area: subject;
    display: flex;
    align-items: center;
    gap: 0.35rem;
    min-width: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  /* A path piece stays whole unless it alone is wider than the log. */
  .seg {
    display: inline-block;
    max-width: 100%;
  }

  .subject.plain {
    font-weight: 400;
  }

  .detail {
    grid-area: detail;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
</style>
