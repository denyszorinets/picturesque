<script lang="ts">
  import { t } from "../i18n";
  import Icon from "../components/Icon.svelte";
  import Critique from "./Critique.svelte";
  import { seriesLabel } from "./series-label";
  import { joinPath } from "./sidecars.svelte";
  import {
    canReveal,
    critiquePhoto,
    getCritique,
    mergePeople,
    renamePerson,
    unmergePerson,
    revealInFolder,
    type CriticStatus,
    type PhotoDetail,
    type PhotoSummary,
  } from "../api";
  import { isPair } from "./pair-view.svelte";
  import { PeopleEditor } from "./people-editor.svelte";
  import { personLabel, personName } from "./person-names.svelte";
  import PersonNameInput from "./PersonNameInput.svelte";

  /** The loupe's side panel: the photo's details, scores and critique. */
  interface Props {
    photo: PhotoSummary | undefined;
    /** The photo's details; loaded by the loupe, so they are ready when
     * the panel opens. */
    detail: PhotoDetail | null;
    detailError: string | null;
    /** Whether critiques are on; checked once per loupe. */
    critic: CriticStatus | null;
    /** The library folder, to show files in the file manager. */
    libraryFolder: string | null;
    /** Shows only the photos of a person. */
    onperson?: (personId: number) => void;
  }

  let { photo, detail, detailError, critic, libraryFolder, onperson }: Props =
    $props();

  /** Renames people from their row; only `rename` is used here. */
  const names = new PeopleEditor(
    { rename: renamePerson, merge: mergePeople, unmerge: unmergePerson },
    async () => {},
  );
  /** The face whose person is being renamed. */
  let editing = $state<number | null>(null);

  async function rename(id: number, name: string) {
    await names.rename(id, name);
    if (!names.error) editing = null;
  }

  const percent = (score: number) => `${Math.round(score * 100)}%`;

  function bytes(n: number): string {
    return n >= 1e6
      ? `${(n / 1e6).toFixed(1)} MB`
      : `${Math.max(1, Math.round(n / 1e3))} KB`;
  }
</script>

<aside class="info" data-testid="loupe-info">
  {#if detail}
    <h2>{photo?.file_name}</h2>
    <dl>
      {#if detail.captured_at}
        <dt>{t("loupe.taken")}</dt>
        <dd>
          {detail.captured_at.replace("T", " ")}{detail.utc_offset
            ? ` (UTC${detail.utc_offset})`
            : ""}
        </dd>
      {/if}
      {#if detail.camera}<dt>{t("loupe.camera")}</dt>
        <dd>{detail.camera}</dd>{/if}
      {#if detail.lens}<dt>{t("loupe.lens")}</dt>
        <dd>{detail.lens}</dd>{/if}
      {#if detail.aperture || detail.shutter || detail.iso || detail.focal_length}
        <dt>{t("loupe.exposure")}</dt>
        <dd data-testid="loupe-exposure">
          {[
            detail.aperture,
            detail.shutter,
            detail.iso ? t("loupe.iso", { iso: String(detail.iso) }) : null,
            detail.focal_length,
          ]
            .filter(Boolean)
            .join(" · ")}
        </dd>
      {/if}
      {#if photo && seriesLabel(photo, true)}
        {@const label = seriesLabel(photo, true)}
        <dt>{t("loupe.series")}</dt>
        <dd data-testid="loupe-series-position">
          {[label?.head, label?.tag].filter(Boolean).join(" · ")}
        </dd>
      {/if}
      {#if detail.score !== null}
        <dt>{t("loupe.score")}</dt>
        <dd data-testid="loupe-score" title={t("loupe.scoreTitle")}>
          {percent(detail.score)}
        </dd>
      {/if}
      {#if detail.quality}
        <dt>{t("loupe.quality")}</dt>
        <dd data-testid="loupe-quality" title={t("loupe.qualityTitle")}>
          {t("loupe.qualityValue", {
            sharpness: percent(detail.quality.sharpness),
            exposure: percent(detail.quality.exposure),
            noise: percent(detail.quality.noise),
          })}
        </dd>
      {/if}
      {#if detail.aesthetic}
        <dt>{t("loupe.aesthetic")}</dt>
        <dd
          data-testid="loupe-aesthetic"
          title={t("loupe.aestheticTitle", {
            rating: detail.aesthetic.rating.toFixed(1),
          })}
        >
          {percent(detail.aesthetic.score)}
        </dd>
      {/if}
      {#if detail.critique_score !== null}
        <dt>{t("loupe.critic")}</dt>
        <dd data-testid="loupe-critic" title={t("loupe.criticTitle")}>
          {percent(detail.critique_score)}
        </dd>
      {/if}
      {#if detail.taste !== null}
        <dt>{t("loupe.taste")}</dt>
        <dd data-testid="loupe-taste" title={t("loupe.tasteTitle")}>
          {percent(detail.taste)}
        </dd>
      {/if}
      {#if detail.faces && detail.faces.length > 0}
        {@const closed = detail.faces.filter((f) => f.eyes_closed).length}
        <dt>{t("loupe.faces")}</dt>
        <dd data-testid="loupe-faces">
          {t(closed > 0 ? "loupe.facesClosed" : "loupe.facesValue", {
            faces: t("count.faces", { count: detail.faces.length }),
            closed,
            sharpest: percent(
              Math.max(...detail.faces.map((f) => f.sharpness)),
            ),
          })}
        </dd>
      {/if}
      {#if detail.people.length > 0 && onperson}
        <dt>{t("loupe.people")}</dt>
        <dd class="people" data-testid="loupe-people">
          {#each detail.people as person (person.face)}
            {@const label = personLabel(person.person_id, person.name)}
            {#if editing === person.face}
              <span class="person">
                <PersonNameInput
                  value={personName(person.person_id, person.name)}
                  label={t("people.name", { person: label })}
                  placeholder={t("people.namePlaceholder")}
                  testid={`loupe-person-name-${person.person_id}`}
                  autofocus
                  onsave={(name) => void rename(person.person_id, name)}
                  oncancel={() => (editing = null)}
                />
              </span>
            {:else}
              <span class="person">
                <button
                  class="link"
                  title={t("loupe.personTitle")}
                  data-testid={`loupe-person-${person.person_id}`}
                  onclick={() => onperson(person.person_id)}
                  >{personName(person.person_id, person.name) === null
                    ? t("loupe.person", {
                        id: String(person.person_id),
                        photos: t("count.photos", { count: person.photos }),
                      })
                    : t("loupe.namedPerson", {
                        name: label,
                        photos: t("count.photos", { count: person.photos }),
                      })}</button
                >
                <button
                  class="rename"
                  aria-label={t("loupe.rename", { person: label })}
                  title={t("loupe.rename", { person: label })}
                  data-testid={`loupe-person-rename-${person.person_id}`}
                  onclick={() => (editing = person.face)}
                  ><Icon name="pencil" /></button
                >
              </span>
            {/if}
          {/each}
          {#if names.error}
            <span class="error" role="alert"
              >{t("people.failed", { error: names.error })}</span
            >
          {/if}
        </dd>
      {/if}
      {#if detail.width && detail.height}<dt>{t("loupe.size")}</dt>
        <dd>{detail.width} × {detail.height}</dd>{/if}
      {#if detail.place}<dt>{t("loupe.place")}</dt>
        <dd>{detail.place}</dd>{/if}
      {#if detail.latitude !== null && detail.longitude !== null}
        <dt>{t("loupe.gps")}</dt>
        <dd>{detail.latitude.toFixed(5)}, {detail.longitude.toFixed(5)}</dd>
      {/if}
      <dt>{t("loupe.files")}</dt>
      <dd>
        {#each detail.files as file (file.path)}
          <div class="file">
            <code>{file.path}</code>
            <span class="muted">{bytes(file.size)}</span>
            {#if libraryFolder && canReveal()}
              {@const folder = libraryFolder}
              <button
                class="link"
                onclick={() => void revealInFolder(joinPath(folder, file.path))}
                title={t("loupe.revealTitle")}
                data-testid="reveal-file">{t("loupe.reveal")}</button
              >
            {/if}
          </div>
        {/each}
      </dd>
    </dl>
  {:else if detailError}
    <p class="error-text">{detailError}</p>
  {/if}
  {#if detail && detail.reasons.length > 0}
    <h3 class="why">{t("loupe.why")}</h3>
    <ul class="reasons" data-testid="loupe-reasons">
      {#each detail.reasons as reason (reason.text)}
        <li class={reason.tone}>
          <span class="mark" aria-hidden="true"
            >{#if reason.tone === "good"}<Icon
                name="check"
              />{:else if reason.tone === "bad"}<Icon
                name="x-mark"
              />{:else}•{/if}</span
          >{reason.text}
        </li>
      {/each}
    </ul>
  {/if}
  {#if photo}
    <Critique
      photoId={photo.id}
      status={critic}
      load={getCritique}
      run={critiquePhoto}
    />
  {/if}
  <p class="keys muted">
    {photo && isPair(photo) ? t("loupe.keysPair") : t("loupe.keys")}
  </p>
</aside>

<style>
  .info {
    width: 20rem;
    flex-shrink: 0;
    padding: 1.2rem;
    background: #171716;
    border-left: 1px solid #2a2a27;
    overflow-y: auto;
    font-size: 0.85rem;
  }

  .info h2 {
    font-size: 1rem;
    overflow-wrap: anywhere;
    margin-bottom: 0.8rem;
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.45rem 0.8rem;
    margin: 0;
  }

  dt {
    color: #9a9a94;
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .file {
    margin-bottom: 0.2rem;
  }

  .people {
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.6rem;
  }

  .person {
    display: inline-flex;
    align-items: center;
    gap: 0.2rem;
  }

  .people .error {
    color: var(--danger);
  }

  .people button {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
    text-decoration: underline;
  }

  .people button.rename {
    color: var(--muted);
    text-decoration: none;
  }

  .why {
    margin: 1.2rem 0 0.4rem;
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #9a9a94;
  }

  .reasons {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .reasons li {
    display: flex;
    gap: 0.5rem;
  }

  .mark {
    width: 1rem;
    flex-shrink: 0;
    display: inline-flex;
    justify-content: center;
    align-items: center;
    font-weight: 700;
    --icon-size: 0.95rem;
  }

  .reasons .good .mark {
    color: #3fb36b;
  }

  .reasons .bad .mark {
    color: #ef6a5b;
  }

  .reasons .info .mark {
    color: #9a9a94;
  }

  .keys {
    margin-top: 1.5rem;
    font-size: 0.8rem;
  }

  .keys:lang(zh-Hans) {
    white-space: pre-wrap;
    tab-size: 5em;
  }

  @media (max-width: 900px) {
    .info {
      display: none;
    }
  }
</style>
