import { expect, test } from "@playwright/test";
import { jpeg } from "./fixtures";
import { call, importFiles } from "./helpers";

type Page = { total: number; photos: { id: number }[] };
type PersonView = {
  id: number;
  name: string | null;
  photos: number;
  best_photo_id: number;
  face: { x: number; y: number; width: number; height: number } | null;
};

// The end-to-end library has no face models, so the backend groups no
// people. The two commands that report people are answered here; the
// person filter itself runs in the backend (covered by the infra tests).
test("browses photos by person from the loupe and the filters", async ({
  page,
  request,
}) => {
  const DAY = "2201-05-05";
  await importFiles(request, {
    "people/a.JPG": { bytes: jpeg(17001), time: new Date(`${DAY}T10:00:00`) },
    "people/b.JPG": { bytes: jpeg(17002), time: new Date(`${DAY}T11:00:00`) },
  });
  const day = await call<Page>(request, "query_photos", { from: DAY, to: DAY });
  expect(day.total).toBe(2);
  const [first] = day.photos;
  const PERSON = 77;

  // The backend knows the commands and the filter.
  expect(await call<PersonView[]>(request, "people", null)).toEqual([]);
  expect(
    (await call<Page>(request, "query_photos", { person: PERSON })).total,
  ).toBe(0);

  const person: PersonView = {
    id: PERSON,
    name: null,
    photos: 2,
    best_photo_id: first!.id,
    face: { x: 0.3, y: 0.2, width: 0.2, height: 0.2 },
  };
  await page.route("**/api/commands/people", (route) =>
    route.fulfill({ json: [person] }),
  );
  await page.route("**/api/commands/get_photo", async (route) => {
    const response = await route.fetch();
    const detail = (await response.json()) as Record<string, unknown>;
    await route.fulfill({
      response,
      json: { ...detail, people: [{ face: 0, person_id: PERSON, photos: 2 }] },
    });
  });
  const sent: unknown[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/api/commands/query_photos"))
      sent.push(r.postDataJSON());
  });

  await page.goto("/");
  await page.getByTestId("filter-from").fill(DAY);
  await page.getByTestId("filter-to").fill(DAY);
  await expect(page.getByTestId("library-count")).toHaveText("2 photos");

  // The loupe names the person of a face; choosing them filters the library.
  await page.locator(`[data-photo-id="${first!.id}"]`).click();
  await page.keyboard.press("Enter");
  await page.getByTestId(`loupe-person-${PERSON}`).click();
  await expect(page.getByTestId("loupe")).toBeHidden();
  await expect(page.getByText(`Person ${PERSON}`).first()).toBeVisible();
  await expect
    .poll(() => sent.some((q) => (q as { person?: number }).person === PERSON))
    .toBe(true);

  // People in view: the face is pressed while its filter is on, and a
  // click clears it.
  const face = page.getByTestId(`person-${PERSON}`);
  await expect(face).toHaveAttribute("aria-pressed", "true");
  await face.click();
  await expect(face).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByTestId("library-count")).toHaveText("2 photos");
  await face.click();
  await expect(face).toHaveAttribute("aria-pressed", "true");
});

// Naming and merging: the commands are answered here, like `people`, and
// the backend's own handling is covered by the app and infra tests.
test("names people and merges two of them, with undo", async ({
  page,
  request,
}) => {
  const DAY = "2201-05-06";
  await importFiles(request, {
    "names/a.JPG": { bytes: jpeg(17011), time: new Date(`${DAY}T10:00:00`) },
    "names/b.JPG": { bytes: jpeg(17012), time: new Date(`${DAY}T11:00:00`) },
  });
  const day = await call<Page>(request, "query_photos", { from: DAY, to: DAY });
  const [first, second] = day.photos;
  const face = { x: 0.3, y: 0.2, width: 0.2, height: 0.2 };
  let list: PersonView[] = [
    { id: 81, name: null, photos: 3, best_photo_id: first!.id, face },
    { id: 82, name: "Bo", photos: 2, best_photo_id: second!.id, face },
  ];
  const commands: string[] = [];
  await page.route("**/api/commands/people", (route) =>
    route.fulfill({ json: list }),
  );
  await page.route("**/api/commands/rename_person", async (route) => {
    const { id, name } = route.request().postDataJSON() as {
      id: number;
      name: string | null;
    };
    commands.push(`rename ${id} ${name}`);
    list = list.map((p) => (p.id === id ? { ...p, name } : p));
    await route.fulfill({ json: null });
  });
  const before = list;
  await page.route("**/api/commands/merge_people", async (route) => {
    const { into, from } = route.request().postDataJSON() as {
      into: number;
      from: number[];
    };
    commands.push(`merge ${into} ${from.join(",")}`);
    list = [{ ...list[0]!, photos: 5 }];
    await route.fulfill({ json: null });
  });
  await page.route("**/api/commands/unmerge_person", async (route) => {
    const { id } = route.request().postDataJSON() as { id: number };
    commands.push(`unmerge ${id}`);
    list = before.map((p) => (p.id === 81 ? { ...p, name: "Ana" } : p));
    await route.fulfill({ json: null });
  });

  await page.goto("/");
  await page.getByTestId("filter-from").fill(DAY);
  await page.getByTestId("filter-to").fill(DAY);
  await expect(page.getByTestId("library-count")).toHaveText("2 photos");

  // Choose a person and name them; the filter chip shows the name.
  await page.getByTestId("person-81").click();
  const name = page.getByTestId("person-name");
  await name.fill("Ana");
  await name.press("Enter");
  await expect.poll(() => commands).toEqual(["rename 81 Ana"]);
  await expect(page.getByTestId("person-81")).toHaveAttribute(
    "aria-label",
    "Ana",
  );

  // Merge Bo into Ana: both have names, so it asks again.
  await page.getByTestId("person-merge").click();
  await page.getByTestId("person-82").click();
  await expect(page.getByTestId("person-82")).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await page.getByTestId("person-merge-confirm").click();
  await expect(page.getByTestId("person-merge-named")).toBeVisible();
  await page.getByTestId("person-merge-confirm").click();
  await expect(page.getByTestId("person-merged")).toContainText(
    "Merged into Ana.",
  );
  await expect(page.getByTestId("person-82")).toBeHidden();

  // Undo shows Bo again.
  await page.getByTestId("person-merge-undo").click();
  await expect(page.getByTestId("person-82")).toBeVisible();
  await expect(page.getByTestId("person-merged")).toBeHidden();
  expect(commands).toEqual(["rename 81 Ana", "merge 81 82", "unmerge 82"]);

  // The loupe shows the name and renames the person too.
  // (The end-to-end backend knows no person 81: clear its filter first.)
  await page.getByTestId("person-81").click();
  await expect(page.getByTestId("library-count")).toHaveText("2 photos");
  await page.route("**/api/commands/get_photo", async (route) => {
    const response = await route.fetch();
    const detail = (await response.json()) as Record<string, unknown>;
    const people = [{ face: 0, person_id: 81, name: "Ana", photos: 3 }];
    await route.fulfill({ response, json: { ...detail, people } });
  });
  await page.locator(`[data-photo-id="${first!.id}"]`).click();
  await page.keyboard.press("Enter");
  await expect(page.getByTestId("loupe-person-81")).toHaveText(
    "Ana · 3 photos",
  );
  await page.getByTestId("loupe-person-rename-81").click();
  const field = page.getByTestId("loupe-person-name-81");
  await field.fill("Anna");
  await field.press("Enter");
  await expect(page.getByTestId("loupe-person-81")).toHaveText(
    "Anna · 3 photos",
  );
  expect(commands.at(-1)).toBe("rename 81 Anna");
});
