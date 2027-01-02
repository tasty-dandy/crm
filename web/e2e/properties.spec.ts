import { addProperty, expect, nameIt, test, act } from "./company.ts";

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
  await act(page, "Ajouter un champ");
  await label.fill("Effectif");
  await create.click();
  const english = page.getByLabel("Nom en anglais", { exact: true });
  await expect(english).toHaveAttribute("aria-invalid", "true");
  await english.fill("Head count");
  await expect(page.getByText("head_count", { exact: true })).toBeVisible();
  await type.selectOption("Nombre");
  await create.click();
  await expect(page.getByText("Le champ « Effectif » est créé.")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Effectif Nombre" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(page.getByText("0 compte", { exact: true })).toBeVisible();

  await table.click();
  await act(page, "Ajouter un champ");
  await nameIt(page, "Origine", "Origin");
  await type.selectOption("Date");
  // Placed before the other one.
  await page.getByLabel("Place", { exact: true }).selectOption("En premier");
  await create.click();
  await expect(page.getByText("Le champ « Origine » est créé.")).toBeVisible();
  await expect(rows.nth(10)).toContainText("Origine");
  await expect(rows.nth(11)).toContainText("Effectif");
  await page.getByLabel("Place", { exact: true }).selectOption("Après Effectif");
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await expect(rows.nth(11)).toContainText("Origine");

  // Neither a field of the table itself, nor twice the same.
  await table.click();
  await act(page, "Ajouter un champ");
  await nameIt(page, "statut", "Status");
  await create.click();
  await expect(page.getByText("Le champ « Statut » existe déjà dans la table Comptes")).toBeVisible();
  await expect(label).toHaveValue("statut");
  await nameIt(page, "effectif", "Head count");
  await create.click();
  await expect(page.getByText("La propriété « Effectif » existe déjà")).toBeVisible();
  // Nothing typed is lost without a word.
  await diagram.getByRole("button", { name: "Origine Date" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Continuer la saisie" }).click();
  await expect(label).toHaveValue("effectif");
  await page.getByRole("button", { name: "Annuler" }).click();
  await dialog.getByRole("button", { name: "Quitter sans enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Comptes" })).toBeVisible();

  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByLabel("Origine").fill("2026-12-28");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Origine : vide → 28 décembre 2026")).toBeVisible();

  // Archived when a record uses it, deleted otherwise.
  await page.getByRole("link", { name: "Modules" }).click();
  await diagram.getByRole("button", { name: "Effectif Nombre" }).click();
  await expect(page.getByRole("button", { name: "Archiver" })).toHaveCount(0);
  await page.getByRole("button", { name: "Supprimer", exact: true }).click();
  await dialog.getByRole("button", { name: "Supprimer le champ" }).click();
  await expect(page.getByText("Le champ « Effectif » est supprimé.")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Effectif Nombre" })).toHaveCount(0);
  await diagram.getByRole("button", { name: "Origine Date" }).click();
  await expect(page.getByRole("button", { name: "Supprimer", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Archiver" }).click();
  await expect(page.getByText("Champ archivé")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Origine Date" })).toHaveCount(0);
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.getByText("Origine : vide → 28 décembre 2026")).toBeVisible();
  await expect(page.locator("dt", { hasText: "Origine" })).toHaveCount(0);

  await page.getByRole("link", { name: "Modules" }).click();
  await page.getByRole("button", { name: "Origine Date" }).click();
  await page.getByRole("button", { name: "Restaurer" }).click();
  await expect(diagram.getByRole("button", { name: "Origine Date" })).toBeVisible();
});

test("a group of fields repeated in a record", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "objets");
  await act(page, "Ajouter un champ");
  await nameIt(page, "Sites");
  await page.getByLabel("Type", { exact: true }).selectOption("Groupe de champs");
  await page.getByLabel("Plusieurs").selectOption("Oui");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByRole("heading", { name: "Sites", exact: true })).toBeVisible();
  await expect(page.getByText("Aucun champ pour le moment.")).toBeVisible();
  // The names of the table can be used again in the group.
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  // The grid of the group has a name too, and stays for an instant.
  await expect(page.getByRole("heading", { name: "Nouveau champ" })).toBeVisible();
  await nameIt(page, "Nom", "Name");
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
  await page.getByRole("button", { name: "Actions" }).click();
  await expect(page.getByRole("menuitem")).toHaveText(["Voir les fiches"]);
  await page.keyboard.press("Escape");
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

test("several fields are made one after the other, and all that is missing is told at once", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  await admin.open(page, "objets/account/tables/accounts.accounts/nouveau-champ");
  const grid = page.locator(".pg");
  const name = grid.getByLabel("Nom", { exact: true });
  const english = grid.getByLabel("Nom en anglais", { exact: true });
  // Ready to type.
  await expect(name).toBeFocused();
  await grid.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(name).toHaveAttribute("aria-invalid", "true");
  await expect(english).toHaveAttribute("aria-invalid", "true");

  const another = grid.getByRole("button", { name: "Créer et ajouter un autre" });
  await name.fill("Étage");
  await english.fill("Floor");
  await expect(name).not.toHaveAttribute("aria-invalid", "true");
  await another.click();
  await expect(grid.getByText("Le champ « Étage » est créé.")).toBeVisible();
  await expect(name).toHaveValue("");
  await expect(name).toBeFocused();
  await page.keyboard.type("Digicode");
  await english.fill("Door code");
  await another.click();
  await expect(grid.getByText("Le champ « Digicode » est créé.")).toBeVisible();
  // Nothing is left to save.
  await grid.getByRole("button", { name: "Annuler" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  await expect(diagram.getByText("Étage")).toBeVisible();
  await expect(diagram.getByText("Digicode")).toBeVisible();
});

test("what is typed stays while the fields change", async ({ page, company }) => {
  const admin = await company.admin();
  const schema = await admin.api("PUT", "/schemas/tables/accounts");
  const fields = `/schemas/${schema.id}/fields`;
  const field = (key: string, name: string, required = false) => ({
    key,
    labels: { fr: name },
    type: "text",
    multiple: false,
    required,
  });
  const priority = await admin.api("POST", fields, field("priority", "Priorité"));
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `comptes/${id}/modifier`);
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  await page.getByLabel("Priorité").fill("Haute");

  // Someone else removes this field, and adds one that is required.
  await admin.api("DELETE", `${fields}/${priority.id}`);
  await admin.api("POST", fields, field("origin", "Origine", true));
  const save = page.getByRole("button", { name: "Enregistrer la fiche" });
  await save.click();
  await expect(
    page.getByText("Le champ « Priorité » vient d'être retiré. Votre fiche n'est pas enregistrée."),
  ).toBeVisible();
  await expect(page.getByLabel("Priorité")).toHaveCount(0);
  await expect(page.getByLabel("Nom")).toHaveValue("Brasserie du Quai");
  const origin = page.getByLabel("Origine");
  await expect(origin).toBeVisible();
  await origin.fill("Salon");
  await save.click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();

  // Nobody typed in the field that has just become required.
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await expect(origin).toHaveValue("Salon");
  await admin.api("POST", fields, field("zone", "Zone", true));
  await save.click();
  const zone = page.getByLabel("Zone");
  await expect(zone).toHaveAttribute("aria-invalid", "true");
  await zone.fill("Nord");
  await save.click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
});
