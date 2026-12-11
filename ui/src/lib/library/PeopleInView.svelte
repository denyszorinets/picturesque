<script lang="ts">
  import { t } from "../i18n";
  import { imageUrl, people as loadPeople } from "../api";
  import type { Filters } from "./filters.svelte";
  import { PeopleInView, faceCrop } from "./people-in-view.svelte";

  /** The people in the photos shown; choosing one filters by them. */
  interface Props {
    filters: Filters;
  }

  let { filters }: Props = $props();

  const people = new PeopleInView(loadPeople);

  let last: string | null = null;
  $effect(() => {
    const query = filters.toQuery();
    delete query.person;
    const key = JSON.stringify(query);
    if (key === last) return;
    last = key;
    void people.refresh(query);
  });
</script>

{#if people.list.length > 0}
  <div class="people" data-testid="people-in-view">
    <span>{t("filter.peopleInView")}</span>
    <div class="faces">
      {#each people.list as person (person.id)}
        <button
          class="face"
          class:on={filters.person === person.id}
          aria-pressed={filters.person === person.id}
          title={t("filter.personTitle", {
            photos: t("count.photos", { count: person.photos }),
          })}
          aria-label={t("filter.chip.person", { id: String(person.id) })}
          data-testid={`person-${person.id}`}
          onclick={() =>
            (filters.person = filters.person === person.id ? null : person.id)}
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
  .face img {
    position: absolute;
    top: 0;
    left: 0;
    max-width: none;
  }
</style>
