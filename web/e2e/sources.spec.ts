import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("an account tells what happened to its leads", async ({ page, company }) => {
  test.setTimeout(120_000);
  const claire = await company.admin();
  const lead = async (name: string) => claire.api("POST", "/contacts", { contact: { last_name: name } });
  await lead("Lambert");
  await lead("Petit");

  // The setting, in the grid: only for a link to records.
  await claire.open(page, "objets/account/tables/accounts.accounts/nouveau-champ");
  const grid = page.locator(".pg");
  await expect(grid).toBeVisible(SLOW);
  await nameIt(page, "Vient de", "Came from");
  await grid.getByLabel("Type", { exact: true }).selectOption({ label: "Lien vers un objet" });
  const tells = grid.getByLabel("Montrer aussi son historique", { exact: true });
  const target = grid.getByLabel("Vers", { exact: true });
  await target.selectOption({ label: "Membre de l'entreprise" });
  await expect(tells).toHaveCount(0);
  await target.selectOption({ label: "Contact" });
  await expect(tells).toHaveValue("false");
  await grid.getByLabel("Plusieurs", { exact: true }).selectOption({ label: "Oui" });
  await tells.selectOption({ label: "Oui" });
  await shot(page, "sources-field");
  await page.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(page).toHaveURL(/\/champs\//, SLOW);
  await expect(tells).toHaveValue("true");

  // Both leads are chosen on the account.
  const account = await claire.account("Café Élan");
  await claire.open(page, `comptes/${account.id}/modifier`);
  const leads = page.getByRole("group", { name: /^Vient de/ });
  for (const name of ["Lambert", "Petit"]) {
    await leads.getByRole("button", { name: "Ajouter : Vient de" }).click(SLOW);
    await leads.getByRole("searchbox").fill(name);
    await leads.getByRole("button", { name }).click();
  }
  await shot(page, "sources-chosen");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();

  const history = page.getByRole("region", { name: "Historique" }).or(
    page.locator("section").filter({ has: page.getByRole("heading", { name: "Historique" }) }),
  );
  const lines = history.first().locator(".timeline > li");
  await expect(lines).toHaveCount(4, SLOW);
  await expect(lines.first()).toContainText("Cette fiche");
  await expect(lines.last()).toContainText("Lambert");
  await shot(page, "sources-history");
  await page.getByRole("button", { name: "Cette fiche seulement" }).click();
  await expect(lines).toHaveCount(2);
  await page.getByRole("button", { name: "Tout", exact: true }).click();

  // Each line leads to its record, which says what it gave.
  await lines.last().getByRole("link", { name: "Lambert" }).click();
  await expect(page).toHaveURL(/\/contacts\//);
  await expect(page.getByText("A donné")).toBeVisible(SLOW);
  await expect(page.getByRole("link", { name: "Café Élan" })).toBeVisible();
  await shot(page, "sources-gave");
});
