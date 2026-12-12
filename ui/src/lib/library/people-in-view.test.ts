import { describe, expect, it } from "vitest";
import type { PersonView, PhotoQuery } from "../api";
import { faceCrop, MAX_SHOWN, PeopleInView } from "./people-in-view.svelte";
import { personLabel } from "./person-names.svelte";

const person = (id: number): PersonView => ({
  id,
  photos: 2,
  name: null,
  best_photo_id: id * 10,
  face: { x: 0.25, y: 0.5, width: 0.1, height: 0.1 },
});

describe("PeopleInView", () => {
  it("loads people without the person filter", async () => {
    const asked: PhotoQuery[] = [];
    const people = new PeopleInView(async (q) => {
      asked.push(q);
      return [person(1)];
    });
    await people.refresh({ person: 4, best_only: true });
    expect(asked).toEqual([{ best_only: true }]);
    expect(people.list.map((p) => p.id)).toEqual([1]);
  });

  it("keeps the latest answer and caps the list", async () => {
    let release: (l: PersonView[]) => void = () => {};
    let call = 0;
    const people = new PeopleInView((): Promise<PersonView[]> => {
      call += 1;
      if (call === 1) return new Promise((r) => (release = r));
      return Promise.resolve(
        Array.from({ length: MAX_SHOWN + 5 }, (_, i) => person(i + 1)),
      );
    });
    const first = people.refresh({});
    await people.refresh({ flags: ["pick"] });
    release([person(99)]);
    await first;
    expect(people.list.length).toBe(MAX_SHOWN);
    expect(people.list[0]!.id).toBe(1);
  });

  it("shows nothing when loading fails", async () => {
    const people = new PeopleInView(() => Promise.reject(new Error("down")));
    await people.refresh({});
    expect(people.list).toEqual([]);
  });
});

describe("faceCrop", () => {
  it("scales the face to fill the square and shifts to it", () => {
    expect(faceCrop(person(1).face)).toBe(
      "width: 1000.00%; transform: translate(-25.00%, -50.00%)",
    );
  });

  it("shows the whole photo without a face", () => {
    expect(faceCrop(null)).toBe("width: 100%");
  });
});

describe("PeopleInView names", () => {
  it("remembers names and reloads the last query", async () => {
    const asked: PhotoQuery[] = [];
    const people = new PeopleInView(async (q) => {
      asked.push(q);
      return [{ ...person(5), name: "Ana" }];
    });
    await people.refresh({ best_only: true });
    await people.reload();
    expect(asked).toEqual([{ best_only: true }, { best_only: true }]);
    expect(personLabel(5)).toBe("Ana");
  });
});
