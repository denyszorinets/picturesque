import { expect, test } from "@playwright/test";
import { call, drawn, importFiles } from "./helpers";

type Summary = {
  id: number;
  quality: number | null;
  flag: string;
  suggested_reject: string | null;
};

test("suggests rejecting the blurred photo of a series and A accepts it", async ({
  page,
  request,
}) => {
  const DAY = "2009-09-09";
  await page.goto("/");
  await importFiles(request, {
    "suggest/sharp.JPG": {
      bytes: await drawn(page, 0, 140),
      time: new Date(`${DAY}T10:00:00`),
    },
    "suggest/soft.JPG": {
      bytes: await drawn(page, 12, 140),
      time: new Date(`${DAY}T10:00:02`),
    },
  });
  const photos = async () =>
    (
      await call<{ photos: Summary[] }>(request, "query_photos", {
        from: DAY,
        to: DAY,
        sort: "captured_asc",
      })
    ).photos;
  await expect
    .poll(async () => (await photos()).every((p) => p.quality !== null), {
      timeout: 60_000,
    })
    .toBe(true);
  const [sharp, soft] = await photos();
  await call(request, "edit_series", { photo_id: soft!.id, edit: "join" });
  await expect
    .poll(async () => (await photos()).map((p) => p.suggested_reject))
    .toEqual([null, "blurred"]);
  expect(sharp!.flag).toBe("unflagged");

  await page.reload();
  await page.getByTestId("filter-from").fill(DAY);
  await page.getByTestId("filter-to").fill(DAY);
  const tiles = page.getByTestId("timeline").locator("button.tile");
  await expect(tiles).toHaveCount(2);
  await expect(page.getByTestId("tile-suggested-reject")).toHaveCount(1);

  // A rejects the suggestions of the selected photo's series.
  await tiles.first().click();
  await page.keyboard.press("a");
  await expect(tiles.locator(".badge.reject")).toHaveCount(1);
  await expect(page.getByTestId("tile-suggested-reject")).toHaveCount(0);
  await expect(page.getByTestId("series-note")).toHaveText(
    "Rejected 1 suggested photo (Ctrl+Z to undo)",
  );
  expect((await photos()).map((p) => p.flag)).toEqual(["unflagged", "reject"]);

  // Undo brings the suggestion back.
  await page.keyboard.press("Control+z");
  await expect(page.getByTestId("tile-suggested-reject")).toHaveCount(1);

  // Turning the setting off removes the suggestions.
  await call(request, "update_settings", {
    auto_pick: { suggest_rejects: false },
  });
  await expect
    .poll(async () => (await photos()).map((p) => p.suggested_reject))
    .toEqual([null, null]);

  // Leave the shared library as it was.
  await call(request, "update_settings", {
    auto_pick: { suggest_rejects: true },
  });
  await call(request, "edit_series", { photo_id: soft!.id, edit: null });
});
