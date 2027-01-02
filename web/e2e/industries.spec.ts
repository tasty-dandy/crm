import { expect, nameIt, test } from "./company.ts";

test("choosing the tree of industries of the company", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "objets/account/tables/accounts.industries");
  const list = page.getByRole("button", { name: "Secteurs d'activité, Liste de valeurs" });
  const grid = page.locator(".pg");
  const values = grid.getByRole("listitem");
  const label = page.getByLabel("Nom", { exact: true });
  const parent = page.getByLabel("Fait partie de");
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  await expect(grid.getByText("Aucune valeur pour le moment.")).toBeVisible();
  const add = async (name: string, inside?: string) => {
    if (inside) {
      await grid.getByRole("button", { name: inside }).click();
      await grid.getByRole("button", { name: `Ajouter dans ${inside}` }).click();
    } else {
      await grid.getByRole("button", { name: "Ajouter une valeur" }).click();
    }
    await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
    await nameIt(page, name);
    await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  };
  for (const [name, inside] of [["Bâtiment"], ["Commerce"], ["Restauration", "Commerce"], ["Bar", "Restauration"]]) {
    await add(name!, inside);
    await expect(grid.getByText(`« ${name} » est ajoutée.`)).toBeVisible();
    await grid.getByRole("button", { name: "Fermer" }).click();
    // From a part, it goes back to what contains it.
    if (inside) await grid.getByRole("button", { name: "Secteurs d'activité", exact: true }).click();
  }
  await expect(values.filter({ hasText: "Bar" })).toHaveAttribute("aria-level", "3");
  await add("commerce");
  await expect(grid.getByText("« Commerce » existe déjà dans cette liste.")).toBeVisible();
  await grid.getByRole("button", { name: "Fermer" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Quitter sans enregistrer" }).click();
  await grid.getByRole("button", { name: "Commerce" }).click();
  await page.getByLabel("Place", { exact: true }).selectOption("En premier");
  await save.click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await list.click();
  await expect(values.first()).toContainText("Commerce");

  // Moved with what is below it, and never offered to go in itself.
  await grid.getByRole("button", { name: "Restauration" }).click();
  await expect(parent.getByRole("option")).toHaveText(["Premier niveau", "Commerce", "Bâtiment"]);
  await label.fill("Hôtels et restaurants");
  await parent.selectOption("Premier niveau");
  // At the end of its new siblings, unless told otherwise.
  await expect(page.getByLabel("Place", { exact: true }).locator("option:checked")).toHaveText("Après Bâtiment");
  await page.getByLabel("Place", { exact: true }).selectOption("Après Commerce");
  await save.click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await list.click();
  await expect(values).toHaveText([/^Commerce/, /^Hôtels et restaurants/, /^Bar/, /^Bâtiment/]);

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

  // Withdrawn with what is below it, but kept by the account.
  await page.getByRole("link", { name: "Modules" }).click();
  await list.click();
  await expect(values.filter({ hasText: "Bar" })).toContainText("1 compte");
  await grid.getByRole("button", { name: "Bâtiment" }).click();
  await expect(grid.getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  await grid.getByRole("button", { name: "Retirer" }).click();
  await expect(dialog.getByText("Aucune fiche ne l'a.")).toBeVisible();
  await dialog.getByRole("button", { name: "Retirer" }).click();
  await expect(grid.getByText("« Bâtiment » est retirée.")).toBeVisible();
  await list.click();
  await grid.getByRole("button", { name: "Hôtels et restaurants" }).click();
  await grid.getByRole("button", { name: "Retirer" }).click();
  await expect(dialog).toContainText(
    "Ce qu'elle contient ne sera plus proposé non plus : « Bar ».",
  );
  await expect(dialog).toContainText("Fiches concernées, avec ce qu'elle contient : 1 compte.");
  await expect(dialog).toContainText(
    "Remettre « Hôtels et restaurants » remettra aussi ce qu'elle contient.",
  );
  await dialog.getByRole("button", { name: "Retirer" }).click();
  await expect(grid.getByRole("button", { name: "Remettre" })).toBeVisible();
  await list.click();
  await expect(grid.getByRole("button", { name: "Valeurs (1)" })).toBeVisible();
  await expect(grid.getByRole("button", { name: "Valeurs retirées" })).toBeVisible();
  await expect(values).toHaveText([
    /^Commerce/,
    /^Hôtels et restaurantsInutilisée$/,
    /^Hôtels et restaurants › Bar1 compte$/,
    /^Bâtiment/,
  ]);

  // The account that has the lower one is to change, and is only offered what is left.
  await page.goto(`/${company.slug}/comptes/${id}`);
  const industry = page.locator(".fact", { hasText: "Secteur" });
  await expect(industry).toContainText("Hôtels et restaurants › Bar À changer");
  await industry.getByRole("button", { name: "Choisir une autre valeur" }).click();
  const choice = dialog.getByLabel("Secteur");
  await expect(choice.locator("option:not([hidden])")).toHaveText(["Sans secteur", "Commerce"]);
  await expect(dialog.getByText("Cette valeur n'est plus proposée.")).toBeVisible();
  await dialog.getByRole("button", { name: "Annuler" }).click();

  // The lower one only comes back with the one that contains it.
  await page.goto(`/${company.slug}/objets/account/tables/accounts.industries`);
  await grid.getByRole("button", { name: "Hôtels et restaurants › Bar" }).click();
  await expect(grid).toContainText("Elle fait partie de « Hôtels et restaurants », qui est retirée.");
  await expect(grid.getByRole("button", { name: "Remettre" })).toHaveCount(0);
  await grid.getByRole("button", { name: "Ouvrir Hôtels et restaurants" }).click();
  await grid.getByRole("button", { name: "Remettre" }).click();
  await expect(
    grid.getByText("« Hôtels et restaurants » est de nouveau proposée dans les fiches."),
  ).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(industry).toContainText("Hôtels et restaurants › Bar");
  await expect(page.getByText("À changer")).toHaveCount(0);
});

test("only administrators change the industries", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.industry("Commerce");
  const marc = await company.member(admin, "Marc Delage", ["accounts.read", "accounts.write"]);
  await marc.open(page, "objets/account/tables/accounts.industries");
  await expect(page.getByRole("button", { name: "Ajouter une valeur" })).toBeDisabled();
  await page.getByRole("button", { name: "Commerce" }).click();
  await expect(page.getByRole("button", { name: "Enregistrer" })).toBeDisabled();
});
