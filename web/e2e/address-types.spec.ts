import { expect, test } from "./company.ts";

test("choosing the types of address of the company", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "reglages");
  const section = page.getByRole("region", { name: "Types d'adresse" });
  const first = section.getByRole("listitem").first();
  await expect(first).toContainText("Facturation");

  const label = section.getByLabel("Nouveau type");
  await label.fill("facturation");
  await section.getByRole("button", { name: "Ajouter le type" }).click();
  await expect(section.getByText("Le type « Facturation » existe déjà")).toBeVisible();
  await label.fill("Siège social");
  await section.getByRole("button", { name: "Ajouter le type" }).click();
  await expect(section.getByRole("button", { name: "Descendre Siège social" })).toBeVisible();
  await expect(label).toHaveValue("");
  for (const after of ["Autre", "Livraison", "Facturation"]) {
    await section.getByRole("button", { name: "Monter Siège social" }).click();
    await expect(
      section.getByRole("listitem").filter({ hasText: "Siège social" }).locator("+ li"),
    ).toContainText(after);
  }

  await section.getByRole("button", { name: "Supprimer Autre" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer le type" }).click();
  await expect(section.getByText("Autre", { exact: true })).toHaveCount(0);

  // Offered in this order, the first by default.
  await page.goto(`/${company.slug}/comptes/${id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Utilisée pour").getByRole("option")).toHaveText([
    "Siège social",
    "Facturation",
    "Livraison",
  ]);
  await dialog.getByLabel("Adresse", { exact: true }).fill("3 quai des Brasseurs");
  await dialog.getByLabel("Ville").fill("Nantes");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(page.getByText("Siège social, Nantes")).toBeVisible();

  // Used: it is archived, and the address keeps it.
  await page.getByRole("link", { name: "Réglages" }).click();
  await section.getByRole("button", { name: "Modifier Siège social" }).click();
  await dialog.getByLabel("Nom").fill("Siège");
  await dialog.getByRole("button", { name: "Enregistrer" }).click();
  await expect(section.getByRole("button", { name: "Supprimer Siège" })).toHaveCount(0);
  await section.getByRole("button", { name: "Archiver Siège" }).click();
  await expect(section.getByRole("heading", { name: "Types archivés" })).toBeVisible();
  await expect(section.getByRole("button", { name: "Restaurer Siège" })).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.getByText("Siège, Nantes")).toBeVisible();
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  await expect(dialog.getByLabel("Utilisée pour").getByRole("option")).toHaveCount(2);
});

test("only administrators change the types of address", async ({ page, company }) => {
  const admin = await company.admin();
  const marc = await company.member(admin, "Marc Delage", ["accounts.read", "accounts.write"]);
  await marc.open(page, "reglages");
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  const section = page.getByRole("region", { name: "Types d'adresse" });
  await expect(section.getByRole("button", { name: "Modifier Facturation" })).toBeDisabled();
  await expect(section.getByRole("button", { name: "Ajouter le type" })).toBeDisabled();
});
