import { expect, test } from "@playwright/test";

test("the interface follows the system language and can be set", async ({
  page,
}) => {
  await page.goto("/");
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "Settings" })
    .click();
  // English is the default, and the only language so far.
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  const language = page.getByTestId("language");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(language.locator("option").first()).toHaveText(
    "Same as the system (English)",
  );

  // A chosen language is kept on this computer, without saving settings.
  await language.selectOption("en");
  await page.reload();
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "Settings" })
    .click();
  await expect(page.getByTestId("language")).toHaveValue("en");
  await page.getByTestId("language").selectOption("");
  expect(
    await page.evaluate(() => localStorage.getItem("picturesque.language")),
  ).toBeNull();
});
