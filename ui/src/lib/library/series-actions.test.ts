import { describe, expect, it, vi } from "vitest";
import type {
  PhotoPage,
  PhotoQuery,
  PhotoSummary,
  SeriesEditView,
  SeriesView,
} from "../api";
import { LibraryCursor } from "./library-cursor.svelte";
import { Selection } from "./selection.svelte";
import {
  SeriesActions,
  type Rejecter,
  type SeriesApi,
} from "./series-actions.svelte";

function photo(
  id: number,
  series: number | null = 1,
  extra: Partial<PhotoSummary> = {},
): PhotoSummary {
  return {
    id,
    flag: "unflagged",
    series_id: series,
    series_size: series === null ? 0 : 3,
    pose: null,
    best_in_series: false,
    suggested_reject: null,
    ...extra,
  } as PhotoSummary;
}

function series(ids: number[], extra: Partial<SeriesView> = {}): SeriesView {
  return {
    series_id: 1,
    photo_ids: ids,
    edit: null,
    pose_edit: null,
    ranking: ids.map((photo_id, i) => ({ photo_id, score: 1 - i / 10 })),
    ...extra,
  } as SeriesView;
}

function setup(photos = [photo(1), photo(2), photo(3)]) {
  const list = {
    photos,
    get total() {
      return this.photos.length;
    },
    refresh: vi.fn(async () => {}),
    ensureLoaded: async () => {},
  };
  const api = {
    photoSeries: vi.fn(async () => series([3, 1, 2])),
    editSeries: vi.fn(
      async (_id: number, _edit: SeriesEditView | null, _level: string) =>
        series([1, 2, 3]),
    ),
    chooseBest: vi.fn(async () => series([1, 2, 3])),
    queryPhotos: vi.fn(
      async (q: PhotoQuery): Promise<PhotoPage> =>
        ({
          photos: (q.photo_ids ?? []).map((id) =>
            photo(id, 1, { suggested_reject: id === 2 ? "blurred" : null }),
          ),
          next_cursor: null,
        }) as unknown as PhotoPage,
    ),
  } satisfies SeriesApi;
  const rejecter = { flagPhotos: vi.fn(async () => {}) } satisfies Rejecter;
  const selection = new Selection();
  const cursor = new LibraryCursor(list, selection, api);
  const actions = new SeriesActions(
    api,
    list,
    selection,
    cursor,
    () => rejecter,
  );
  return { list, api, rejecter, selection, cursor, actions };
}

describe("SeriesActions", () => {
  it("compares the time group when the current view contains only one shot", async () => {
    const { api, actions, cursor } = setup();
    api.photoSeries.mockResolvedValue(series([2], { photo_ids: [1, 2, 3] }));
    cursor.open(1);
    await actions.openCompare();
    expect(actions.compare).toEqual({ ids: [1, 2, 3], activeId: 2 });
    expect(cursor.loupe).toBeNull();
  });

  it("reports a stale group instead of silently ignoring compare", async () => {
    const { api, actions, selection } = setup();
    api.photoSeries.mockResolvedValue(series([1]));
    selection.click(0);
    await actions.openCompare();
    expect(actions.error).toMatch(/series/i);
    expect(actions.compare).toBeNull();
  });

  it("compares the target photo's series, best first, closing the loupe", async () => {
    const { cursor, actions } = setup();
    cursor.open(0);

    await actions.openCompare();

    expect(actions.compare).toEqual({
      ids: [3, 1, 2],
      activeId: 1,
      scores: { 3: 1, 1: 0.9, 2: 0.8 },
    });
    expect(cursor.loupe).toBeNull();
  });

  it("compares the selected photos, in timeline order", async () => {
    const { selection, actions, api } = setup();
    selection.click(2);
    selection.click(0, { toggle: true });

    await actions.openCompare();

    expect(actions.compare).toEqual({ ids: [1, 3], activeId: 1 });
    expect(api.photoSeries).not.toHaveBeenCalled();
  });

  it("explains that comparing needs a series", async () => {
    const { selection, actions } = setup([photo(1, null)]);
    selection.click(0);

    await actions.openCompare();

    expect(actions.compare).toBeNull();
    expect(actions.error).toMatch(/series/i);
  });

  it("selects the photo a comparison ended on", () => {
    const { selection, actions } = setup();
    actions.compare = { ids: [1, 3] };
    actions.closeCompare(3);
    expect(actions.compare).toBeNull();
    expect(selection.focus).toBe(2);
  });

  it("rejects the open suggested rejects of the series, with a note", async () => {
    const { selection, actions, rejecter } = setup();
    selection.click(0);

    await actions.acceptSuggestedRejects();

    expect(rejecter.flagPhotos).toHaveBeenCalledWith(
      [expect.objectContaining({ id: 2 })],
      "reject",
    );
    expect(actions.note).toMatch(/1/);
  });

  it("does nothing on a photo outside any series", async () => {
    const { selection, actions, api } = setup([photo(1, null)]);
    selection.click(0);

    await actions.acceptSuggestedRejects();
    await actions.chooseBest();

    expect(api.photoSeries).not.toHaveBeenCalled();
    expect(api.chooseBest).not.toHaveBeenCalled();
  });

  it.each([
    [false, true],
    [true, false],
  ])(
    "makes a photo the best (already best: %s) and refreshes",
    async (best, choose) => {
      const { selection, actions, api, list } = setup([
        photo(1, 1, { best_in_series: best }),
      ]);
      selection.click(0);

      await actions.chooseBest();

      expect(api.chooseBest).toHaveBeenCalledWith(1, choose);
      expect(list.refresh).toHaveBeenCalled();
    },
  );

  it("reports a failed action", async () => {
    const { selection, actions, api } = setup();
    api.chooseBest.mockRejectedValueOnce(new Error("busy"));
    selection.click(0);

    await actions.chooseBest();

    expect(actions.error).toBe("busy");
  });

  it.each<[SeriesEditView | null, SeriesEditView | null]>([
    [null, "split"],
    ["split", null],
  ])(
    "splits a series (current edit %s → %s) and keeps the focus on the photo",
    async (current, sent) => {
      const { selection, actions, api, list } = setup();
      api.photoSeries.mockResolvedValueOnce(
        series([1, 2, 3], { edit: current }),
      );
      list.refresh.mockImplementationOnce(async () => {
        list.photos = [photo(2), photo(3), photo(1)];
      });
      selection.click(0);

      await actions.correct("split");

      expect(api.editSeries).toHaveBeenCalledWith(1, sent, "group");
      expect(selection.focus).toBe(2);
    },
  );

  it("only splits poses of people and animals", async () => {
    const { selection, actions, api } = setup();
    selection.click(0);

    await actions.correct("split", "pose");

    expect(api.editSeries).not.toHaveBeenCalled();
    expect(actions.error).not.toBeNull();
  });

  it.each([
    ["a", false, "photoSeries"],
    ["B", false, "chooseBest"],
    ["s", true, "photoSeries"],
  ] as const)("runs the %s key", async (key, shift, call) => {
    const { selection, actions, api } = setup([photo(1, 1, { pose: 1 })]);
    selection.click(0);

    expect(actions.key(key, shift)).toBe(true);
    await vi.waitFor(() => expect(api[call]).toHaveBeenCalled());
  });

  it("ignores other keys", () => {
    const { actions } = setup();
    expect(actions.key("q", false)).toBe(false);
  });
});
