import { expect, nameIt, test } from "./company.ts";

test("choosing the types of address of the company", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "objets");
  const list = page.getByRole("button", { name: "Types d'adresse, Liste de valeurs" });
  const grid = page.locator(".pg");
  const values = grid.getByRole("listitem");
  const label = page.getByLabel("Nom", { exact: true });
  await list.click();
  await expect(values).toHaveText(["FacturationInutilisée", "LivraisonInutilisée", "AutreInutilisée"]);
  await expect(grid.getByRole("button", { name: "Adresses, Type" })).toBeVisible();

  await grid.getByRole("button", { name: "Ajouter une valeur" }).click();
  await nameIt(page, "facturation", "Billing");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByText("« Facturation » existe déjà dans cette liste.")).toBeVisible();
  await expect(label).toHaveAttribute("aria-invalid", "true");
  await nameIt(page, "Siège social", "Head office");
  await grid.getByLabel("Place", { exact: true }).selectOption("En premier");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByText("« Siège social » est ajoutée.")).toBeVisible();
  // The next one goes right after it.
  await expect(grid.getByLabel("Place", { exact: true }).locator("option:checked")).toHaveText(
    "Après Siège social",
  );
  await grid.getByRole("button", { name: "Fermer" }).click();
  await expect(values.first()).toContainText("Siège social");

  await grid.getByRole("button", { name: "Autre" }).click();
  await grid.getByRole("button", { name: "Retirer" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Retirer" }).click();
  await expect(grid.getByText("« Autre » est retirée.")).toBeVisible();
  await list.click();
  // Among those withdrawn.
  await expect(values).toHaveCount(4);
  await expect(values.last()).toContainText("Autre");

  // Offered in this order, the first by default.
  await page.goto(`/${company.slug}/comptes/${id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  await expect(dialog.getByLabel("Utilisée pour").getByRole("option")).toHaveText([
    "Siège social",
    "Facturation",
    "Livraison",
  ]);
  await dialog.getByLabel("Adresse", { exact: true }).fill("3 quai des Brasseurs");
  await dialog.getByLabel("Ville").fill("Nantes");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(page.getByText("Siège social, Nantes")).toBeVisible();

  // Used, it is withdrawn the same way, and the address keeps it.
  await page.getByRole("link", { name: "Modules" }).click();
  await list.click();
  await expect(values.first()).toContainText("1 compte");
  await grid.getByRole("button", { name: "Siège social" }).click();
  await label.fill("Siège");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Siège", exact: true })).toBeVisible();
  await expect(grid.getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  await grid.getByRole("button", { name: "Retirer" }).click();
  await expect(dialog).toContainText(
    "1 compte l'a et la garde : sa fiche dira de la changer.",
  );
  await dialog.getByRole("button", { name: "Retirer" }).click();
  await expect(grid.getByRole("button", { name: "Remettre" })).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.getByText("Siège, Nantes")).toBeVisible();
  const address = page.getByRole("listitem").filter({ hasText: "3 quai des Brasseurs" });
  await expect(address).toContainText("Siège À changer");
  await address.getByRole("button", { name: "Choisir une autre valeur" }).click();
  await expect(dialog.getByText("Cette valeur n'est plus proposée.")).toBeVisible();
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  await expect(dialog.getByLabel("Utilisée pour").getByRole("option")).toHaveCount(2);

  // One must remain.
  await page.goto(`/${company.slug}/objets/account/tables/accounts.address_types`);
  await grid.getByRole("button", { name: "Livraison" }).click();
  await grid.getByRole("button", { name: "Retirer" }).click();
  await dialog.getByRole("button", { name: "Retirer" }).click();
  await list.click();
  await grid.getByRole("button", { name: "Facturation" }).click();
  await expect(grid.getByText("Il faut garder au moins une valeur.")).toBeVisible();
  await expect(grid.getByRole("button", { name: "Retirer" })).toBeDisabled();
});

test("only administrators change the types of address", async ({ page, company }) => {
  const admin = await company.admin();
  const marc = await company.member(admin, "Marc Delage", ["accounts.read", "schemas.write"]);
  await marc.open(page, "objets/account/tables/accounts.address_types");
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Ajouter une valeur" })).toBeDisabled();
  await page.getByRole("button", { name: "Facturation" }).click();
  await expect(page.getByRole("button", { name: "Enregistrer" })).toBeDisabled();
});
