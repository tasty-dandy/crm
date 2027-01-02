import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("the CRM gives each account its number", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  const { id } = await admin.api("PUT", "/schemas/tables/accounts");
  const input = { key: "number", labels: { fr: "Numéro", en: "Number" }, type: "text", multiple: false };
  const field = await admin.api("POST", `/schemas/${id}/fields`, input);
  const old = await admin.account("Ancien client");

  // What is there already gets a number too, once someone said that they know.
  await page.setViewportSize({ width: 1500, height: 950 });
  await admin.open(page, `objets/account/tables/accounts.accounts/champs/${field.id}`);
  const grid = page.locator(".pg");
  await expect(grid).toBeVisible(SLOW);
  await grid.getByLabel("Se remplit").selectOption({ label: "Avec un numéro automatique" });
  await expect(grid.getByLabel("Obligatoire")).toHaveCount(0);
  await expect(grid.getByLabel("Compteur", { exact: true })).toHaveValue("account_number", SLOW);
  await expect(grid.getByText("C-00001")).toBeVisible();
  // A rule that does not count is told at once.
  const rule = grid.getByLabel("Règle du numéro");
  await rule.fill('"C"');
  await expect(grid.getByText("Cette règle ne compte pas", { exact: false })).toBeVisible(SLOW);
  await rule.fill('"CL-" + autonum("account_number")');
  await expect(grid.getByText("CL-00001")).toBeVisible(SLOW);
  await shot(page, "numbers-rule");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const asked = page.getByRole("dialog", { name: "Marquer « Numéro » ?" });
  await expect(asked).toContainText("1 fiche existe déjà.");
  await shot(page, "numbers-asked");
  await asked.getByRole("button", { name: "Continuer" }).click();
  await expect(asked).toHaveCount(0, SLOW);
  type Values = { extended: Record<string, unknown> };
  const number = async (account: string) =>
    (await admin.api<Values>("GET", `/accounts/${account}`)).extended["number"];
  await expect.poll(() => number(old.id), SLOW).toBe("CL-00001");

  // Its counter goes further, and the next account follows.
  await page.reload();
  await grid.getByRole("button", { name: "Avancer" }).click(SLOW);
  const further = page.getByRole("dialog", { name: "Avancer le compteur" });
  await further.getByLabel("Prochain numéro, ici").fill("4000");
  await further.getByRole("button", { name: "Avancer" }).click();
  await expect(further).toHaveCount(0);
  await expect(grid.getByText("CL-04000")).toBeVisible(SLOW);
  await shot(page, "numbers-counter");

  // Nobody types it, on a new record nor later.
  await admin.open(page, "comptes/nouveau");
  await page.getByLabel("Nom", { exact: true }).fill("Nouveau client", SLOW);
  await page.getByRole("button", { name: "Créer le compte" }).click();
  const fact = page.locator("dl.facts > div", { hasText: "Numéro" });
  await expect(fact).toContainText("CL-04000", SLOW);
  await page.goto(`${page.url()}/modifier`);
  await expect(page.getByLabel("Numéro", { exact: true })).toHaveText("CL-04000", SLOW);
  await expect(page.getByText("En lecture seule.", { exact: false })).toBeVisible();
  await shot(page, "numbers-record");
});
