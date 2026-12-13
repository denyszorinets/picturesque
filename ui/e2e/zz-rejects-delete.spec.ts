import { existsSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { jpeg } from "./fixtures";
import { LIBRARY, call, importFiles } from "./helpers";

type Detail = { files: { path: string }[] };
type Page = { photos: { id: number; file_name: string }[] };

// Named zz-* on purpose: deleting rejects removes every reject of the shared
// library, which earlier specs still use, so this runs last.
test("deletes rejects for good and skips them when imported again", async ({
  page,
  request,
}) => {
  const DAY = "2010-06-06";
  const drop = jpeg(9911);
  await importFiles(request, {
    "del/keep.JPG": { bytes: jpeg(9912), time: new Date(`${DAY}T10:00:00`) },
    "del/drop.JPG": { bytes: drop, time: new Date(`${DAY}T11:00:00`) },
  });
  const list = async () =>
    (await call<Page>(request, "query_photos", { from: DAY, to: DAY })).photos;
  const dropId = (await list()).find((p) => p.file_name === "drop.JPG")!.id;
  const keepId = (await list()).find((p) => p.file_name === "keep.JPG")!.id;
  await call(request, "set_decisions", {
    changes: [{ photo_id: dropId, flag: "reject" }],
  });
  const path = (await call<Detail>(request, "get_photo", { photo_id: dropId }))
    .files[0]!.path;
  expect(existsSync(join(LIBRARY, path))).toBe(true);

  await page.goto("/");
  await page.getByTestId("rejects-delete-open").click();
  await expect(page.getByTestId("rejects-delete-summary")).toContainText(
    "rejected photo",
  );
  await expect(page.getByTestId("rejects-delete-dialog")).toContainText(
    "Deleting is permanent",
  );
  // Cancelling deletes nothing.
  await page.getByTestId("rejects-delete-cancel").click();
  expect(existsSync(join(LIBRARY, path))).toBe(true);

  await page.getByTestId("rejects-delete-open").click();
  await page.getByTestId("rejects-delete-go").click();
  await expect(page.getByTestId("rejects-delete-result")).toContainText(
    "freed",
  );
  expect(existsSync(join(LIBRARY, path))).toBe(false);
  const left = (await list()).map((p) => p.id);
  expect(left).not.toContain(dropId);
  expect(left).toContain(keepId);
  await page.getByRole("button", { name: "Done" }).click();

  // The same file, imported again, is skipped as a deleted reject.
  await importFiles(request, {
    "del-again/drop.JPG": { bytes: drop, time: new Date(`${DAY}T11:00:00`) },
  });
  expect((await list()).map((p) => p.id)).not.toContain(dropId);
  expect((await list()).some((p) => p.file_name === "drop.JPG")).toBe(false);
  const jobs = await call<{ error: string | null; stage: string }[]>(
    request,
    "pipeline_jobs",
    { limit: 50, filter: "duplicate" },
  );
  expect(jobs.some((j) => j.error?.includes("deleted as a reject"))).toBe(true);

  // Forgetting them lets the file in again.
  await call(request, "forget_deleted_rejects", null);
  await expect
    .poll(async () => (await list()).some((p) => p.file_name === "drop.JPG"))
    .toBe(true);
});
