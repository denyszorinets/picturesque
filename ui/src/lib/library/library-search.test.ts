import { describe, expect, it, vi } from "vitest";
import type { PhotoQuery } from "../api";
import { LibrarySearch, type SearchApi } from "./library-search.svelte";
import type { Ranking } from "./store.svelte";

function setup(search: SearchApi["searchPhotos"]) {
  const setFilter = vi.fn(
    async (_filter: PhotoQuery, _ranking?: Ranking | null) => {},
  );
  const library = new LibrarySearch(
    { searchPhotos: search },
    { setFilter },
    (text) => `Matching “${text}”`,
  );
  return { library, setFilter };
}

describe("LibrarySearch", () => {
  it("shows the filtered photos without a search text", async () => {
    const search = vi.fn(async () => []);
    const { library, setFilter } = setup(search);

    await library.apply({ flags: ["pick"] }, "");

    expect(search).not.toHaveBeenCalled();
    expect(setFilter).toHaveBeenCalledWith({ flags: ["pick"] });
    expect(library.searching).toBe(false);
  });

  it("shows the results in their order, under a heading", async () => {
    const { library, setFilter } = setup(async () => [
      { photo_id: 7 },
      { photo_id: 3 },
    ]);

    const done = library.apply({}, "beach");
    expect(library.searching).toBe(true);
    await done;

    expect(setFilter).toHaveBeenCalledWith(
      {},
      { ids: [7, 3], label: "Matching “beach”" },
    );
    expect(library.searching).toBe(false);
    expect(library.error).toBeNull();
  });

  it("reports a failed search", async () => {
    const { library, setFilter } = setup(async () => {
      throw new Error("no index");
    });

    await library.apply({}, "beach");

    expect(library.error).toBe("no index");
    expect(library.searching).toBe(false);
    expect(setFilter).not.toHaveBeenCalled();
  });

  it("lets a newer search win over one still running", async () => {
    let finishFirst: (found: { photo_id: number }[]) => void = () => {};
    const search = vi
      .fn<SearchApi["searchPhotos"]>()
      .mockImplementationOnce(
        () => new Promise((resolve) => (finishFirst = resolve)),
      )
      .mockResolvedValueOnce([{ photo_id: 2 }]);
    const { library, setFilter } = setup(search);

    const first = library.apply({}, "old");
    await library.apply({}, "new");
    finishFirst([{ photo_id: 1 }]);
    await first;

    expect(setFilter).toHaveBeenCalledTimes(1);
    expect(setFilter).toHaveBeenCalledWith(
      {},
      { ids: [2], label: "Matching “new”" },
    );
  });

  it("clears an old error when the search is cleared", async () => {
    const { library } = setup(async () => {
      throw new Error("no index");
    });
    await library.apply({}, "beach");

    await library.apply({}, "");

    expect(library.error).toBeNull();
  });
});
