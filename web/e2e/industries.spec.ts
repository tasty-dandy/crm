import { expect, test } from "./company.ts";

test("choosing the tree of industries of the company", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "reglages");
  const section = page.getByRole("region", { name: "Secteurs d'activité" });
  const dialog = page.getByRole("dialog");
  await expect(section.getByText("Aucun secteur pour l'instant.")).toBeVisible();
  const add = async (name: string, button: string) => {
    await section.getByRole("button", { name: button, exact: true }).click();
    await dialog.getByLabel("Nom").fill(name);
    await dialog.getByRole("button", { name: "Enregistrer" }).click();
  };
  await add("Bâtiment", "Ajouter un secteur");
  await add("Commerce", "Ajouter un secteur");
  await add("Restauration", "Ajouter dans Commerce");
  await add("Bar", "Ajouter dans Restauration");
  await expect(section.locator(".tree .tree .tree")).toContainText("Bar");
  await add("commerce", "Ajouter un secteur");
  await expect(dialog.getByText("Le secteur « Commerce » existe déjà à cet endroit.")).toBeVisible();
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await section.getByRole("button", { name: "Monter Commerce" }).click();
  await expect(section.locator(".tree").first().locator("> li").first()).toContainText("Commerce");

  // Moved with what is below it, and never offered to go in itself.
  await section.getByRole("button", { name: "Modifier Restauration" }).click();
  await expect(dialog.getByLabel("Placé dans").getByRole("option")).toHaveText([
    "Premier niveau",
    "Commerce",
    "Bâtiment",
  ]);
  await dialog.getByLabel("Nom").fill("Hôtels et restaurants");
  await dialog.getByLabel("Placé dans").selectOption("Premier niveau");
  await dialog.getByRole("button", { name: "Enregistrer" }).click();
  await expect(section.getByRole("button", { name: "Descendre Hôtels et restaurants" })).toBeVisible();

  // Chosen on an account, and found again from the industry above.
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByLabel("Secteur").selectOption("Hôtels et restaurants › Bar");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.locator(".facts").first()).toContainText("Hôtels et restaurants › Bar");
  await expect(page.getByText("Secteur : vide → Hôtels et restaurants › Bar")).toBeVisible();
  await page.goto(`/${company.slug}/comptes`);
  await page.getByLabel("Secteur").selectOption("Hôtels et restaurants");
  await expect(page.getByRole("link", { name: "Brasserie" })).toBeVisible();
  await page.getByLabel("Secteur").selectOption("Commerce");
  await expect(page.getByText("Aucun compte ne correspond")).toBeVisible();

  // Archived with what is below it, but kept by the account.
  await page.getByRole("link", { name: "Réglages" }).click();
  await expect(section.getByRole("button", { name: "Supprimer Bar" })).toHaveCount(0);
  await section.getByRole("button", { name: "Archiver Hôtels et restaurants" }).click();
  await expect(section.getByRole("button", { name: "Restaurer Hôtels et restaurants" })).toBeVisible();
  await section.getByRole("button", { name: "Supprimer Bâtiment" }).click();
  await dialog.getByRole("button", { name: "Supprimer le secteur" }).click();
  await expect(section.getByText("Bâtiment")).toHaveCount(0);
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await expect(page.getByLabel("Secteur").getByRole("option")).toHaveText([
    "Sans secteur",
    "Commerce",
    "Hôtels et restaurants › Bar",
  ]);
});

test("only administrators change the industries", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.industry("Commerce");
  const marc = await company.member(admin, "Marc Delage", ["accounts.read", "accounts.write"]);
  await marc.open(page, "reglages");
  const section = page.getByRole("region", { name: "Secteurs d'activité" });
  await expect(section.getByRole("button", { name: "Modifier Commerce" })).toBeDisabled();
  await expect(section.getByRole("button", { name: "Ajouter un secteur" })).toBeDisabled();
});
