<script lang="ts">
  import { untrack } from "svelte";
  import { t } from "../i18n";
  import {
    imageUrl,
    mergePeople,
    people as loadPeople,
    renamePerson,
    unmergePerson,
  } from "../api";
  import Icon from "../components/Icon.svelte";
  import type { Filters } from "./filters.svelte";
  import { PeopleInView, faceCrop } from "./people-in-view.svelte";
  import { PeopleEditor } from "./people-editor.svelte";
  import { personLabel, personName } from "./person-names.svelte";
  import PersonNameInput from "./PersonNameInput.svelte";

  /** The people in the photos shown; choosing one filters by them, and the
   * chosen person can be named or merged with others. */
  interface Props {
    filters: Filters;
  }

  let { filters }: Props = $props();

  const people = new PeopleInView(loadPeople);
  const editor = new PeopleEditor(
    { rename: renamePerson, merge: mergePeople, unmerge: unmergePerson },
    () => people.reload(),
  );

  let last: string | null = null;
  $effect(() => {
    const query = filters.toQuery();
    delete query.person;
    const key = JSON.stringify(query);
    if (key === last) return;
    last = key;
    void people.refresh(query);
  });

  // Choosing another person ends a merge in progress.
  $effect(() => {
    void filters.person;
    untrack(() => editor.cancelMerge());
  });

  const chosen = $derived(people.list.find((p) => p.id === filters.person));

  function choose(id: number) {
    if (editor.merging && chosen && id !== chosen.id) editor.toggle(id);
    else filters.person = filters.person === id ? null : id;
  }
</script>

{#if people.list.length > 0}
  <div class="people" data-testid="people-in-view">
    <span>{t("filter.peopleInView")}</span>
    <div class="faces">
      {#each people.list as person (person.id)}
        <button
          class="face"
          class:on={filters.person === person.id}
          class:picked={editor.merging?.includes(person.id)}
          aria-pressed={editor.merging && chosen && person.id !== chosen.id
            ? editor.merging.includes(person.id)
            : filters.person === person.id}
          title={`${personLabel(person.id, person.name)} · ${t(
            "filter.personTitle",
            {
              photos: t("count.photos", { count: person.photos }),
            },
          )}`}
          aria-label={personLabel(person.id, person.name)}
          data-testid={`person-${person.id}`}
          onclick={() => choose(person.id)}
        >
          <img
            src={imageUrl(person.best_photo_id, "grid")}
            alt=""
            loading="lazy"
            style={faceCrop(person.face)}
          />
        </button>
      {/each}
    </div>

    {#if chosen}
      <div class="editor" data-testid="person-editor">
        <PersonNameInput
          value={personName(chosen.id, chosen.name)}
          label={t("people.name", {
            person: personLabel(chosen.id, chosen.name),
          })}
          placeholder={t("people.namePlaceholder")}
          disabled={editor.busy}
          testid="person-name"
          onsave={(name) => void editor.rename(chosen.id, name)}
        />
        {#if editor.merging === null}
          <button
            title={t("people.mergeTitle")}
            data-testid="person-merge"
            onclick={() => editor.startMerge()}>{t("people.merge")}</button
          >
        {:else}
          <p class="hint">{t("people.mergeHint")}</p>
          {#if editor.confirming}
            <p class="warn" data-testid="person-merge-named">
              {t("people.mergeNamed", {
                name: personLabel(chosen.id, chosen.name),
              })}
            </p>
          {/if}
          <div class="actions">
            <button
              class="primary"
              disabled={editor.merging.length === 0 || editor.busy}
              data-testid="person-merge-confirm"
              onclick={() => void editor.merge(chosen.id, people.list)}
              >{editor.confirming
                ? t("people.mergeAnyway")
                : t("people.mergeCount", {
                    count: editor.merging.length,
                  })}</button
            >
            <button onclick={() => editor.cancelMerge()}
              >{t("common.cancel")}</button
            >
          </div>
        {/if}
      </div>
    {/if}

    {#if editor.last}
      <p class="status" data-testid="person-merged">
        {t("people.merged", { name: personLabel(editor.last.into) })}
        <button
          disabled={editor.busy}
          data-testid="person-merge-undo"
          onclick={() => void editor.undo()}>{t("common.undo")}</button
        >
        <button
          aria-label={t("common.dismiss")}
          onclick={() => editor.dismiss()}><Icon name="x-mark" /></button
        >
      </p>
    {/if}
    {#if editor.error}
      <p class="warn" role="alert">
        {t("people.failed", { error: editor.error })}
      </p>
    {/if}
  </div>
{/if}

<style>
  .people {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .faces {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  .face {
    position: relative;
    width: 2.75rem;
    height: 2.75rem;
    padding: 0;
    overflow: hidden;
    border-radius: 50%;
    border: 2px solid transparent;
    background: var(--surface);
    cursor: pointer;
  }
  .face.on {
    border-color: var(--accent);
  }
  .face.picked {
    border-color: var(--info);
    border-style: dashed;
  }
  .face img {
    position: absolute;
    top: 0;
    left: 0;
    max-width: none;
  }
  .editor {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .actions {
    display: flex;
    gap: 0.35rem;
  }
  .hint,
  .status,
  .warn {
    margin: 0;
    font-size: 0.85em;
  }
  .hint {
    color: var(--muted);
  }
  .warn {
    color: var(--warn);
  }
  .status {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
</style>
