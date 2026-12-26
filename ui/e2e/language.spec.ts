import { expect, test } from "@playwright/test";

test("the interface follows the system language and can be set", async ({
  page,
}) => {
  await page.goto("/");
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "Settings" })
    .click();
  // Follow the browser's language until the user chooses another one.
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  const language = page.getByTestId("language");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(language.locator("option").first()).toHaveText(
    "Same as the system (English)",
  );

  // A chosen language is kept on this computer, without saving settings.
  await language.selectOption({ label: "简体中文" });
  await expect(page.locator("html")).toHaveAttribute("lang", "zh-Hans");
  await expect(page.getByRole("heading", { name: "设置" })).toBeVisible();
  await page.reload();
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "设置" })
    .click();
  await expect(language).toHaveValue("zh-Hans");
  await language.selectOption("");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(page.getByRole("heading", { name: "Settings" })).toBeVisible();
  expect(
    await page.evaluate(() => localStorage.getItem("picturesque.language")),
  ).toBeNull();
});
