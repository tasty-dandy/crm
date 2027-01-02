import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";

// On a slow computer, a page can be long to come.
const SLOW = { timeout: 20_000 };
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("a total comes from the records that lead there", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  const { id } = await admin.api("PUT", "/schemas/tables/accounts");
  const add = (key: string, fr: string, more: object) =>
    admin.api("POST", `/schemas/${id}/fields`, { key, labels: { fr, en: key }, multiple: false, ...more });
  await add("brand", "Franchise de", { type: "link", target: "accounts" });
  await add("sales", "Ventes de l'année", { type: "number" });
  const condition = { type: "field", field: "status", is: "is", value: "customer" };
  await admin.api("POST", "/guards", {
    labels: { fr: "Boutique ouverte" },
    object: "account",
    definition: { matching: "all", conditions: [condition] },
  });
  const account = (name: string, status: string, extended: object = {}) =>
    admin.api("POST", "/accounts", { name, status, extended });
  const brand = await account("Maison Lumen", "customer");
  await account("Petite enseigne", "customer");
  await account("Lumen Lyon", "customer", { brand: brand.id, sales: 1200 });
  const paris = await account("Lumen Paris", "customer", { brand: brand.id, sales: 800 });
  await account("Lumen Nice", "prospect", { brand: brand.id, sales: 500 });

  // Nothing to compose: a few lines of the grid.
  await page.setViewportSize({ width: 1500, height: 950 });
  await admin.open(page, "objets/account/tables/accounts.accounts/nouveau-champ");
  const grid = page.locator(".pg");
  await expect(grid).toBeVisible(SLOW);
  await nameIt(page, "Ventes du réseau", "Network sales");
  await grid.getByLabel("Type", { exact: true }).selectOption({ label: "Texte" });
  await expect(grid.getByLabel("Se remplit").getByRole("option")).toHaveCount(2);
  await grid.getByLabel("Type", { exact: true }).selectOption({ label: "Nombre" });
  await grid.getByLabel("Se remplit").selectOption({ label: "Avec les fiches reliées" });
  await expect(grid.getByLabel("Obligatoire")).toHaveCount(0);
  await expect(grid.getByLabel("De", { exact: true })).toHaveCount(0);
  await grid.getByLabel("Regarder").selectOption({ label: "Comptes (Franchise de)" });
  await grid.getByLabel("Seulement celles où").selectOption({ label: "Boutique ouverte" });
  await grid.getByLabel("Faire").selectOption({ label: "La somme" });
  const create = page.getByRole("button", { name: "Créer le champ", exact: true });
  await create.click();
  await expect(page).not.toHaveURL(/\/champs\//);
  await shot(page, "gathered-refused");
  await grid.getByLabel("De", { exact: true }).selectOption({ label: "Ventes de l'année" });
  await shot(page, "gathered-field");
  await create.click();
  await expect(page).toHaveURL(/\/champs\//, SLOW);
  await expect(grid.getByLabel("Regarder")).toHaveValue("accounts:extended.brand", SLOW);
  await expect(grid.getByLabel("Faire")).toHaveValue("sum");

  type Values = { extended: Record<string, unknown> };
  const total = async () => (await admin.api<Values>("GET", `/accounts/${brand.id}`)).extended["network_sales"];
  await expect.poll(total, SLOW).toBe(2000);

  // On the record: the result, and what it comes from.
  await admin.open(page, `comptes/${brand.id}`);
  const shown = page.locator("dl.facts > div", { hasText: "Ventes du réseau" });
  await expect(shown.getByText("Calculé")).toBeVisible(SLOW);
  await expect(shown).toContainText(/2\s000/);
  await expect(shown).toContainText("Comptes : 2 (Boutique ouverte)");
  await shot(page, "gathered-record");
  await shown.getByRole("link", { name: "Les voir" }).click();
  await expect(page.getByText("Compte dans « Ventes du réseau »")).toBeVisible(SLOW);
  await expect(page.getByRole("link", { name: "Lumen Lyon" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Lumen Nice" })).toHaveCount(0);
  await shot(page, "gathered-list");
  await page.getByRole("button", { name: "Tout voir" }).click();
  await expect(page.getByRole("link", { name: "Lumen Nice" })).toBeVisible();
  // The list is sorted by it.
  await page.getByLabel("Trier").selectOption({ label: "Ventes du réseau, décroissant" });
  await expect(page.locator("tbody tr").first()).toContainText("Maison Lumen");

  // A record that changes is followed, without reloading the page.
  await admin.open(page, `comptes/${brand.id}`);
  await expect(shown).toContainText(/2\s000/, SLOW);
  await admin.api("POST", `/accounts/${paris.id}/archive`);
  await page.reload();
  await expect(shown).toContainText(/1\s200/, SLOW);
  await expect(shown.getByText("Calcul en cours…")).toHaveCount(0, SLOW);

  // Nobody types it.
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await expect(page.getByLabel("Ventes du réseau Calculé")).toHaveText(/1\s200/, SLOW);
});
