import { expect, test } from "./company.ts";

// Whatever the page reads first in an empty answer.
test.use({ crash: "Cannot read properties of undefined" });

test("a page that fails says so, and the menu still leads elsewhere", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  // An answer that the page cannot read.
  await page.route(`**/api/accounts/${id}`, (route) => route.fulfill({ json: {} }));
  await admin.open(page, `comptes/${id}`);
  const told = page.getByRole("alert").filter({ hasText: "Cette page a rencontré un problème" });
  await expect(told).toBeVisible();
  await expect(page.getByText("Unexpected Application Error")).toHaveCount(0);
  await told.getByText("Détail technique").click();
  await expect(told.locator("pre")).toContainText(`/comptes/${id}`);

  // Elsewhere, nothing is left of it.
  await page.getByRole("link", { name: "Contacts", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Contacts" })).toBeVisible();
  await expect(told).toHaveCount(0);

  // Once it is repaired, reloading is enough.
  await page.goBack();
  await expect(told).toBeVisible();
  await page.unroute(`**/api/accounts/${id}`);
  await told.getByRole("button", { name: "Recharger la page" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie" })).toBeVisible();
});

test("without a menu, the message comes alone", async ({ page, company }) => {
  const admin = await company.admin();
  await page.route("**/api/auth/me", (route) => route.fulfill({ json: {} }));
  await admin.open(page, "comptes");
  await expect(page.getByRole("heading", { name: "Cette page a rencontré un problème" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Recharger la page" })).toBeVisible();
});
