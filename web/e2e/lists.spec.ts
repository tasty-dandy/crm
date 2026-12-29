import { addProperty, expect, test } from "./company.ts";

test("a field, its new list and its values", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const grid = page.locator(".pg");
  const label = page.getByLabel("Nom", { exact: true });
  const list = page.getByLabel("Liste", { exact: true });
  const listName = page.getByLabel("Nom de la liste");
  const key = page.getByLabel("Clé", { exact: true });
  const create = page.getByRole("button", { name: "Créer le champ" });

  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  await expect(page.getByRole("heading", { name: "Nouveau champ" })).toBeVisible();
  await label.fill("Origine du contact");
  await page.getByLabel("Type", { exact: true }).selectOption("Liste de valeurs");
  await create.click();
  await expect(grid.getByText("Choisissez une liste de valeurs.")).toBeVisible();
  await expect(list).toHaveAttribute("aria-invalid", "true");
  await expect(list.getByRole("option", { name: "Secteurs d'activité" })).toHaveCount(1);
  await list.selectOption("＋ Nouvelle liste");
  await listName.fill("types d'adresse");
  await create.click();
  await expect(grid.getByText("existe déjà : choisissez-la")).toBeVisible();
  await expect(listName).toHaveAttribute("aria-invalid", "true");
  await listName.fill("Origines du contact");
  await grid.getByRole("radio", { name: "Plusieurs" }).check();
  await create.click();

  // The list is there, empty, linked to the field.
  await expect(page.getByRole("heading", { name: "Origines du contact" })).toBeVisible();
  await expect(grid.getByText("Le champ et sa liste sont créés.")).toBeVisible();
  await expect(grid.getByText("origines_du_contact", { exact: true })).toBeVisible();
  await expect(grid.getByText("Aucune valeur pour le moment.")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Origine du contact Liste" })).toBeVisible();
  await expect(
    diagram.getByRole("button", { name: "Comptes → Origines du contact" }),
  ).toBeVisible();

  const add = async (name: string, as?: string) => {
    await grid.getByRole("button", { name: "Ajouter une valeur" }).click();
    await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
    await label.fill(name);
    if (as) await key.fill(as);
    await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  };
  await add("Salon");
  await expect(grid.getByText("« Salon » est ajoutée.")).toBeVisible();
  await add("Site web", "web");
  await expect(grid.getByText("« Site web » est ajoutée.")).toBeVisible();
  await add("salon");
  await expect(key).toHaveValue("salon_2");
  await expect(grid.getByText("« Salon » existe déjà dans cette liste.")).toBeVisible();
  await expect(label).toHaveAttribute("aria-invalid", "true");
  await label.fill("Appel");
  await key.fill("salon");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByText("La clé « salon » est déjà prise.")).toBeVisible();
  await expect(key).toHaveAttribute("aria-invalid", "true");
  await key.fill("");
  await expect(key).toHaveValue("appel");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByRole("button", { name: "Valeurs (3)" })).toBeVisible();

  // Several of them in a record, which has their keys.
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  const chosen = page.getByRole("group", { name: "Origine du contact" });
  const more = page.getByLabel("Ajouter : Origine du contact");
  await more.selectOption("Salon");
  await more.selectOption("Site web");
  await more.selectOption("Appel");
  await expect(more).toBeDisabled();
  await chosen.getByRole("button", { name: "Retirer Appel" }).click();
  await expect(chosen.getByRole("listitem")).toHaveCount(2);
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Origine du contact : vide → Salon, Site web")).toBeVisible();
  const saved = () => admin.api<{ extended: unknown }>("GET", `/accounts/${id}`);
  expect((await saved()).extended).toEqual({ origine_du_contact: ["salon", "web"] });

  // Renamed: the records follow, and keep the same key.
  await page.goto(`/${company.slug}/objets/account/tables/origines_du_contact`);
  await expect(grid.getByRole("listitem").first()).toContainText("1 compte");
  await grid.getByRole("button", { name: "Salon" }).click();
  await expect(grid.getByText("salon", { exact: true })).toBeVisible();
  await label.fill("Salon professionnel");
  await grid.getByRole("button", { name: "Enregistrer" }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await expect(grid.getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  await grid.getByRole("button", { name: "Archiver" }).click();
  await expect(grid.getByText("Valeur archivée")).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.locator("dd", { hasText: "Salon professionnel, Site web" })).toBeVisible();

  // A single answer is refused while a record has several.
  await page.goto(`/${company.slug}/objets`);
  await diagram.getByRole("button", { name: "Origine du contact Liste" }).click();
  await grid.getByRole("radio", { name: "Une seule" }).check();
  await grid.getByRole("button", { name: "Enregistrer" }).click();
  await expect(grid.getByText("1 fiche a plusieurs valeurs : corrigez-les d'abord.")).toBeVisible();
  await admin.api("PUT", `/accounts/${id}`, {
    version: 2,
    account: { name: "Brasserie", status: "prospect", extended: { origine_du_contact: ["web"] } },
  });
  await grid.getByRole("button", { name: "Enregistrer" }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  expect((await saved()).extended).toEqual({ origine_du_contact: "web" });
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  // The archived one is not offered any more.
  await expect(page.getByLabel(/^Origine du contact/).getByRole("option")).toHaveCount(3);
  await page.getByLabel(/^Origine du contact/).selectOption("Appel");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Origine du contact : Site web → Appel")).toBeVisible();
});

test("the lists of the CRM serve added fields too, even in a group", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.industry("Commerce");
  const site = await admin.api("POST", "/schemas", { name: "Site" });
  await admin.api("POST", `/schemas/${site.id}/fields`, {
    key: "activity",
    labels: { fr: "Activité" },
    type: "list",
    list: "accounts.industries",
  });
  await addProperty(admin, {
    key: "sites",
    labels: { fr: "Sites" },
    type: "object",
    multiple: true,
    nested_schema_id: site.id,
  });
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `comptes/${id}/modifier`);
  await page.getByRole("button", { name: "Ajouter : Sites" }).click();
  await page.getByLabel(/^Activité/).selectOption("Commerce");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("cell", { name: "Commerce" })).toBeVisible();

  await page.goto(`/${company.slug}/objets/account/tables/accounts.industries`);
  const grid = page.locator(".pg");
  await grid.getByRole("button", { name: "Comptes, Activité" }).click();
  await expect(page.getByRole("heading", { name: "Comptes → Secteurs d'activité" })).toBeVisible();
  await grid.getByRole("button", { name: "Activité", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Activité", exact: true })).toBeVisible();
  await expect(
    grid.getByRole("button", { name: "Secteurs d'activité", exact: true }),
  ).toBeVisible();
});

test("whoever changes the fields changes their lists, and nobody else", async ({ page, company }) => {
  const admin = await company.admin();
  const origins = { labels: { fr: "Origines" }, tree: true };
  const field = { key: "origin", labels: { fr: "Origine" }, type: "list", new_list: origins };
  await addProperty(admin, field);
  const paul = await company.member(admin, "Paul Gervais", ["accounts.read", "schemas.write"]);
  await paul.open(page, "objets/account/tables/origines");
  const grid = page.locator(".pg");
  await grid.getByRole("button", { name: "Ajouter une valeur" }).click();
  await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Salon");
  await expect(page.getByLabel("Fait partie de")).toHaveValue("top");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await grid.getByRole("button", { name: "Salon" }).click();
  await grid.getByRole("button", { name: "Ajouter dans Salon" }).click();
  await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Paris");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByRole("listitem").nth(1)).toHaveAttribute("aria-level", "2");
});

test("without the right to change the fields, their lists are only read", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  const origins = { labels: { fr: "Origines" }, tree: false };
  const field = { key: "origin", labels: { fr: "Origine" }, type: "list", new_list: origins };
  await addProperty(admin, field);
  const marc = await company.member(admin, "Marc Delage", ["accounts.read", "accounts.write"]);
  await marc.open(page, "objets/account/tables/origines");
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Ajouter une valeur" })).toBeDisabled();
});
