import { expect, test } from "@playwright/test";
import { jpeg } from "./fixtures";
import { call, importFiles } from "./helpers";

type Page = { total: number; photos: { id: number }[] };
type PersonView = {
  id: number;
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
