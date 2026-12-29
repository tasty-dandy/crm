import { addProperty, expect, test } from "./company.ts";

test("adding properties, and filling them", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "proprietes");
  await expect(page.getByText("Aucune propriété pour l'instant")).toBeVisible();
  const label = page.getByLabel("Nom");
  const type = page.getByLabel("Type");
  const add = page.getByRole("button", { name: "Ajouter la propriété" });

  await label.fill("Effectif");
  await type.selectOption("Nombre");
  await add.click();
  await expect(page.getByRole("row", { name: "Effectif" })).toContainText("Nombre");

  await label.fill("Origine");
  await type.selectOption("Choix dans une liste");
  await page.getByLabel("Choix 1", { exact: true }).fill("Salon");
  await page.getByLabel("Choix 1", { exact: true }).press("Enter");
  await expect(page.getByLabel("Choix 2", { exact: true })).toBeFocused();
  await page.keyboard.type("Salon");
  await add.click();
  await expect(page.getByLabel("Choix 2", { exact: true })).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("Choix 2", { exact: true }).fill("Site web");
  // Left empty: ignored.
  await page.getByRole("button", { name: "Ajouter un choix" }).click();
  await expect(page.getByLabel("Table à personnaliser")).toHaveValue("accounts");
  await add.click();
  await expect(page.getByRole("row", { name: "Origine" })).toContainText("Choix : Salon, Site web");

  // Neither a field of the table itself, nor twice the same.
  // Emptied once the list is read again.
  await expect(label).toHaveValue("");
  await expect(page.getByText("Champs déjà présents : Nom, Statut,")).toBeVisible();
  await type.selectOption("Texte");
  await label.fill("statut");
  await add.click();
  await expect(page.getByText("Le champ « Statut » existe déjà dans la table Comptes")).toBeVisible();
  await expect(label).toHaveValue("statut");
  await label.fill("effectif");
  await add.click();
  await expect(page.getByText("La propriété « Effectif » existe déjà")).toBeVisible();
  await expect(page.getByRole("row", { name: "Effectif" })).toHaveCount(1);
  await label.fill("");

  await expect(page.getByRole("button", { name: "Monter Effectif" })).toBeDisabled();
  await page.getByRole("button", { name: "Monter Origine" }).click();
  await expect(page.getByRole("row").nth(1)).toContainText("Origine");

  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByLabel("Origine").selectOption("Salon");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Origine : vide → Salon")).toBeVisible();

  // A choice withdrawn, then the property itself.
  await page.getByRole("link", { name: "Propriétés" }).click();
  await page.getByRole("button", { name: "Modifier Origine" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Retirer le choix 1" }).click();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await expect(page.getByLabel("Origine")).toHaveValue("Salon");
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();

  await page.getByRole("link", { name: "Propriétés" }).click();
  // Archived when a record uses it, deleted otherwise.
  await expect(page.getByRole("button", { name: "Archiver Effectif" })).toHaveCount(0);
  await page.getByRole("button", { name: "Supprimer Effectif" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer la propriété" }).click();
  await expect(page.getByRole("row", { name: "Effectif" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Supprimer Origine" })).toHaveCount(0);
  await page.getByRole("button", { name: "Archiver Origine" }).click();
  await expect(page.getByRole("heading", { name: "Propriétés archivées" })).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.getByText("Origine : vide → Salon")).toBeVisible();
  await expect(page.locator("dt", { hasText: "Origine" })).toHaveCount(0);
});

test("a group of fields repeated in a record", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "proprietes");
  await page.getByLabel("Nom").fill("Sites");
  await page.getByLabel("Type").selectOption("Groupe de champs");
  await page.getByLabel("Répétable dans une fiche").check();
  await page.getByRole("button", { name: "Ajouter la propriété" }).click();
  await expect(page.getByRole("heading", { name: "Sites", exact: true })).toBeVisible();
  // The names of the table can be used again in the group.
  await page.getByLabel("Nom").fill("Nom");
  await page.getByRole("button", { name: "Ajouter la propriété" }).click();
  await expect(page.getByRole("button", { name: "Supprimer Nom" })).toBeVisible();
  await page.locator("main").getByRole("link", { name: "Propriétés" }).click();
  await expect(page.getByRole("row", { name: "Sites" })).toContainText("Groupe répétable : Nom");

  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByRole("button", { name: "Ajouter : Sites" }).click();
  await page.getByRole("group", { name: "Sites" }).getByLabel("Nom").fill("Lyon");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Lyon").first()).toBeVisible();
  await page.getByRole("link", { name: "Propriétés" }).click();
  await expect(page.getByRole("button", { name: "Archiver Sites" })).toBeVisible();
  await page.getByRole("link", { name: "Champs de Sites" }).click();
  await expect(page.getByRole("button", { name: "Archiver Nom" })).toBeVisible();
});

test("reading only", async ({ page, company }) => {
  const admin = await company.admin();
  await addProperty(admin, { key: "size", labels: { fr: "Effectif" }, type: "number" });
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  await marc.open(page, "proprietes");
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Modifier Effectif" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Ajouter la propriété" })).toBeDisabled();
});
