import { addProperty, expect, test } from "./company.ts";

test("adding fields, and filling them", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const table = diagram.getByRole("button", { name: "Comptes, Objet" });
  const label = page.getByLabel("Nom", { exact: true });
  const type = page.getByLabel("Type", { exact: true });
  const create = page.getByRole("button", { name: "Créer le champ" });
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  const rows = diagram.getByRole("group", { name: "Comptes, Objet" }).getByRole("button");

  await expect(table).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  await label.fill("Effectif");
  await expect(page.getByText("effectif", { exact: true })).toBeVisible();
  await type.selectOption("Nombre");
  await create.click();
  await expect(page.getByText("Le champ « Effectif » est créé.")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Effectif Nombre" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(page.getByText("0 compte", { exact: true })).toBeVisible();

  await table.click();
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  await label.fill("Origine");
  await type.selectOption("Choix dans une liste");
  await page.getByLabel("Choix 1", { exact: true }).fill("Salon");
  await page.getByLabel("Choix 1", { exact: true }).press("Enter");
  await expect(page.getByLabel("Choix 2", { exact: true })).toBeFocused();
  await page.keyboard.type("Salon");
  await create.click();
  await expect(page.getByLabel("Choix 2", { exact: true })).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("Choix 2", { exact: true }).fill("Site web");
  // Left empty: ignored.
  await page.getByRole("button", { name: "Ajouter un choix" }).click();
  // Placed before the other one.
  await page.getByLabel("Place").selectOption("En premier");
  await create.click();
  await expect(page.getByText("Le champ « Origine » est créé.")).toBeVisible();
  await expect(rows.nth(9)).toContainText("Origine");
  await expect(rows.nth(10)).toContainText("Effectif");
  await page.getByLabel("Place").selectOption("Après Effectif");
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await expect(rows.nth(10)).toContainText("Origine");

  // Neither a field of the table itself, nor twice the same.
  await table.click();
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  await label.fill("statut");
  await create.click();
  await expect(page.getByText("Le champ « Statut » existe déjà dans la table Comptes")).toBeVisible();
  await expect(label).toHaveValue("statut");
  await label.fill("effectif");
  await create.click();
  await expect(page.getByText("La propriété « Effectif » existe déjà")).toBeVisible();
  // Nothing typed is lost without a word.
  await diagram.getByRole("button", { name: "Origine Choix" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Continuer la saisie" }).click();
  await expect(label).toHaveValue("effectif");
  await page.getByRole("button", { name: "Annuler" }).click();
  await dialog.getByRole("button", { name: "Quitter sans enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Comptes" })).toBeVisible();

  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByLabel("Origine").selectOption("Salon");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Origine : vide → Salon")).toBeVisible();

  // A choice withdrawn, then the field itself.
  await page.getByRole("link", { name: "Objets" }).click();
  await diagram.getByRole("button", { name: "Origine Choix" }).click();
  await expect(page.getByText("1 compte", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Retirer le choix 1" }).click();
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await expect(page.getByLabel("Origine")).toHaveValue("Salon");
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();

  // Archived when a record uses it, deleted otherwise.
  await page.getByRole("link", { name: "Objets" }).click();
  await diagram.getByRole("button", { name: "Effectif Nombre" }).click();
  await expect(page.getByRole("button", { name: "Archiver" })).toHaveCount(0);
  await page.getByRole("button", { name: "Supprimer", exact: true }).click();
  await dialog.getByRole("button", { name: "Supprimer le champ" }).click();
  await expect(page.getByText("Le champ « Effectif » est supprimé.")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Effectif Nombre" })).toHaveCount(0);
  await diagram.getByRole("button", { name: "Origine Choix" }).click();
  await expect(page.getByRole("button", { name: "Supprimer", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Archiver" }).click();
  await expect(page.getByText("Champ archivé")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Origine Choix" })).toHaveCount(0);
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.getByText("Origine : vide → Salon")).toBeVisible();
  await expect(page.locator("dt", { hasText: "Origine" })).toHaveCount(0);

  await page.getByRole("link", { name: "Objets" }).click();
  await page.getByRole("button", { name: "Origine Choix" }).click();
  await page.getByRole("button", { name: "Restaurer" }).click();
  await expect(diagram.getByRole("button", { name: "Origine Choix" })).toBeVisible();
});

test("a group of fields repeated in a record", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "objets");
  const label = page.getByLabel("Nom", { exact: true });
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  await label.fill("Sites");
  await page.getByLabel("Type", { exact: true }).selectOption("Groupe de champs");
  await page.getByLabel("Plusieurs").selectOption("Oui");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByRole("heading", { name: "Sites", exact: true })).toBeVisible();
  await expect(page.getByText("Aucun champ pour le moment.")).toBeVisible();
  // The names of the table can be used again in the group.
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  // The grid of the group has a name too, and stays for an instant.
  await expect(page.getByRole("heading", { name: "Nouveau champ" })).toBeVisible();
  await label.fill("Nom");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ « Nom » est créé.")).toBeVisible();
  // Its group stays shown in the diagram, and is one click away.
  await expect(page.getByRole("button", { name: "Sites Groupe" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await page.getByRole("button", { name: "Sites", exact: true }).click();
  await expect(page.getByRole("button", { name: "Ses champs (1)" })).toBeVisible();
  const group = page.url();

  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByRole("button", { name: "Ajouter : Sites" }).click();
  await page.getByRole("group", { name: "Sites" }).getByLabel("Nom").fill("Lyon");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie", exact: true })).toBeVisible();
  await expect(page.getByText("Lyon").first()).toBeVisible();

  // The address that this group had before.
  await page.goto(`/${company.slug}/proprietes/groupes/${group.split("/").at(-1)}`);
  await expect(page).toHaveURL(group);
  await expect(page.getByRole("button", { name: "Archiver" })).toBeVisible();
  await page.locator(".pg").getByRole("button", { name: "Nom Texte" }).click();
  await expect(page.getByText("Au moins une fiche")).toBeVisible();
  await expect(page.getByRole("button", { name: "Archiver" })).toBeVisible();
});

test("reading only", async ({ page, company }) => {
  const admin = await company.admin();
  await addProperty(admin, { key: "size", labels: { fr: "Effectif" }, type: "number" });
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  await marc.open(page, "proprietes?table=contacts");
  await expect(page).toHaveURL(/objets\/contact$/);
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await page.getByRole("link", { name: "Compte", exact: true }).click();
  await expect(page.getByRole("button", { name: "Ajouter un champ" })).toBeDisabled();
  await page.getByRole("button", { name: "Effectif Nombre" }).click();
  await expect(page.getByRole("button", { name: "Enregistrer" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Supprimer" })).toBeDisabled();
  await expect(page.locator(".pg").getByRole("textbox")).toHaveCount(0);
  // Its lists are those of the contacts, which this person cannot see.
  await page.getByRole("link", { name: "Contact", exact: true }).click();
  await expect(page.getByRole("button", { name: "Téléphones, Table liée" })).toBeVisible();
  await expect(page.getByRole("button", { name: /Types de téléphone/ })).toHaveCount(0);
});

test("from several values to a single one, and back", async ({ page, company }) => {
  const admin = await company.admin();
  await addProperty(admin, {
    key: "marques",
    labels: { fr: "Marques" },
    type: "text",
    multiple: true,
  });
  const { id } = await admin.account("Brasserie", { extended: { marques: ["Quai", "Port"] } });
  await admin.account("Forges", { extended: { marques: ["Forge"] } });
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const several = page.getByLabel("Plusieurs");
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  await diagram.getByRole("button", { name: "Marques" }).click();
  await several.selectOption("Non");
  await save.click();
  const refusal = page.getByText("1 fiche a plusieurs valeurs : corrigez-les d'abord.");
  await expect(refusal).toBeVisible();
  await expect(several).toHaveAttribute("aria-invalid", "true");
  await expect(several).toHaveValue("false");

  await admin.api("PUT", `/accounts/${id}`, {
    version: 1,
    account: { name: "Brasserie", status: "prospect", extended: { marques: ["Quai"] } },
  });
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await expect(refusal).toHaveCount(0);
  await expect(page.getByText("2 comptes", { exact: true })).toBeVisible();
  const { extended } = await admin.api<{ extended: unknown }>("GET", `/accounts/${id}`);
  expect(extended).toEqual({ marques: "Quai" });

  await several.selectOption("Oui");
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.locator("dt", { hasText: "Marques" })).toBeVisible();
  await expect(page.locator("dd", { hasText: "Quai" })).toBeVisible();
});
