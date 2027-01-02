import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const IBAN = "FR7630006000011234567890189";
const OTHER = "FR7630006000011234567894417";
const gridOf = (page: Page) => page.locator(".pg");
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("a masked field only tells its end, and the whole value on demand", async ({
  page,
  browser,
  company,
}) => {
  test.slow();
  const admin = await company.admin();
  const { id } = await admin.api("PUT", "/schemas/tables/accounts");
  const iban = { key: "iban", labels: { fr: "IBAN" }, type: "text", multiple: false };
  const field = await admin.api("POST", `/schemas/${id}/fields`, iban);
  const input = { name: "Hôtel des Lilas", status: "customer", extended: { iban: IBAN } };
  const account = await admin.api("POST", "/accounts", input);
  const sales = await company.member(admin, "Paul Renard", ["accounts.write"]);

  // In the grid of the field.
  await admin.open(page, `objets/account/tables/accounts.accounts/champs/${field.id}`);
  const grid = gridOf(page);
  await expect(grid.getByRole("heading", { name: "IBAN", exact: true })).toBeVisible(SLOW);
  await expect(grid.getByLabel("Derniers caractères visibles")).toHaveCount(0);
  await grid.getByLabel("Masqué").selectOption({ label: "Oui" });
  await expect(grid.getByLabel("Derniers caractères visibles")).toHaveValue("4");
  await grid.getByText("Un administrateur le peut toujours.").last().scrollIntoViewIfNeeded();
  await shot(page, "masked-field");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Enregistré")).toBeVisible(SLOW);

  // On the record, for an administrator.
  await admin.open(page, `comptes/${account.id}`);
  await expect(page.getByText("•••• 0189")).toBeVisible(SLOW);
  await page.getByRole("button", { name: "Afficher · IBAN" }).click();
  await expect(page.getByText(IBAN)).toBeVisible();
  await expect(page.getByText("a affiché le champ « IBAN »")).toBeVisible();
  await shot(page, "masked-shown");
  await page.getByRole("button", { name: "Masquer · IBAN" }).click();
  await expect(page.getByText(IBAN)).toHaveCount(0);

  // For someone else: no button, and another value without seeing the one it has.
  const other = await browser.newPage();
  await sales.open(other, `comptes/${account.id}`);
  await expect(other.getByText("•••• 0189")).toBeVisible(SLOW);
  await expect(other.getByText("Paul Renard", { exact: true })).toBeVisible();
  await expect(other.getByText("a affiché le champ « IBAN »")).toBeVisible();
  await expect(other.getByRole("button", { name: "Afficher · IBAN" })).toHaveCount(0);
  await sales.open(other, `comptes/${account.id}/modifier`);
  const typed = other.getByLabel("IBAN");
  await expect(typed).toHaveValue("");
  await expect(other.getByText("Actuellement : •••• 0189.")).toBeVisible();
  await shot(other, "masked-typing");
  await typed.fill(OTHER);
  await other.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(other.getByText("•••• 0189 → •••• 4417")).toBeVisible(SLOW);
  await shot(other, "masked-history");
  await other.close();

  // Told to everyone again: only once someone says so.
  await admin.open(page, `objets/account/tables/accounts.accounts/champs/${field.id}`);
  await grid.getByLabel("Masqué").selectOption({ label: "Non" });
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Tout le monde verra ces valeurs" });
  await shot(page, "masked-unmasking");
  await dialog.getByRole("button", { name: "Ne plus masquer" }).click();
  await expect(dialog).toHaveCount(0);
  // Leaving before it is saved would stop it.
  await expect(grid.getByText("Enregistré")).toBeVisible(SLOW);
  await admin.open(page, `comptes/${account.id}`);
  await expect(page.getByText(OTHER, { exact: true })).toBeVisible(SLOW);
});
