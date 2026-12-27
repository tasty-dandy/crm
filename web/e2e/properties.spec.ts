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
  await page.getByLabel("Choix possibles").fill(" ");
  await add.click();
  await expect(page.getByLabel("Choix possibles")).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("Choix possibles").fill("Salon\nSite web");
  await add.click();
  await expect(page.getByRole("row", { name: "Origine" })).toContainText("Choix : Salon, Site web");

  // Twice the same name.
  await label.fill("Effectif");
  await type.selectOption("Texte");
  await add.click();
  await expect(page.getByRole("row", { name: "Effectif" })).toHaveCount(2);

  await expect(page.getByRole("button", { name: "Monter Effectif" }).first()).toBeDisabled();
  await page.getByRole("button", { name: "Monter Origine" }).click();
  await expect(page.getByRole("row").nth(1)).toContainText("Origine");

  await page.goto(`/${company.slug}/societes/${id}/modifier`);
  await page.getByLabel("Origine").selectOption("Salon");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Origine : vide → Salon")).toBeVisible();

  // A choice withdrawn, then the property itself.
  await page.getByRole("link", { name: "Propriétés" }).click();
  await page.getByRole("button", { name: "Modifier Origine" }).click();
  await page.getByRole("dialog").getByLabel("Choix possibles").fill("Site web");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await page.goto(`/${company.slug}/societes/${id}/modifier`);
  await expect(page.getByLabel("Origine")).toHaveValue("Salon");
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();

  await page.getByRole("link", { name: "Propriétés" }).click();
  await page.getByRole("button", { name: "Modifier Origine" }).click();
  await page.getByRole("button", { name: "Archiver" }).click();
  await expect(page.getByRole("heading", { name: "Propriétés archivées" })).toBeVisible();
  await page.goto(`/${company.slug}/societes/${id}`);
  await expect(page.getByText("Origine : vide → Salon")).toBeVisible();
  await expect(page.locator("dt", { hasText: "Origine" })).toHaveCount(0);
});

test("a structure repeated in a record", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "proprietes");
  await page.getByRole("button", { name: "Nouvelle structure" }).click();
  await page.getByRole("dialog").getByLabel("Nom").fill("Site");
  await page.getByRole("button", { name: "Créer la structure" }).click();
  await expect(page.getByRole("heading", { name: "Site", exact: true })).toBeVisible();
  await page.getByLabel("Nom").fill("Ville");
  await page.getByRole("button", { name: "Ajouter la propriété" }).click();
  await expect(page.getByRole("row", { name: "Ville" })).toBeVisible();

  await page.locator("main").getByRole("link", { name: "Propriétés" }).click();
  await expect(page.getByRole("heading", { name: "Propriétés des sociétés" })).toBeVisible();
  await page.getByLabel("Nom").fill("Sites");
  await page.getByLabel("Type").selectOption("Structure");
  await page.getByLabel("Plusieurs valeurs possibles").check();
  await page.getByRole("button", { name: "Ajouter la propriété" }).click();
  await expect(page.getByRole("row", { name: "Sites" })).toContainText("Liste de « Site »");
  await expect(page.getByText("Site : Ville")).toBeVisible();
});

test("reading only", async ({ page, company }) => {
  const admin = await company.admin();
  await addProperty(admin, { key: "size", label: "Effectif", type: "number" });
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  await marc.open(page, "proprietes");
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Modifier Effectif" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Ajouter la propriété" })).toBeDisabled();
});
