import { addProperty, expect, nameIt, nameList, test, act } from "./company.ts";
import { opened } from "./families.ts";

test("a field, its new list and its values", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const grid = page.locator(".pg");
  const label = page.getByLabel("Nom", { exact: true });
  const list = page.getByLabel("Liste", { exact: true });
  const listName = page.getByLabel("Nom de la liste", { exact: true });
  const key = page.getByLabel("Clé", { exact: true });
  const create = page.getByRole("button", { name: "Créer le champ" });

  await act(page, "Ajouter un champ");
  await expect(page.getByRole("heading", { name: "Nouveau champ" })).toBeVisible();
  await nameIt(page, "Origine du contact", "Contact source");
  await expect(grid.getByText("contact_source", { exact: true })).toBeVisible();
  await page.getByLabel("Type", { exact: true }).selectOption("Liste de valeurs");
  await create.click();
  await expect(grid.getByText("Choisissez une liste de valeurs.")).toBeVisible();
  await expect(list).toHaveAttribute("aria-invalid", "true");
  await expect(list.getByRole("option", { name: "Secteurs d'activité" })).toHaveCount(1);
  await list.selectOption("＋ Nouvelle liste");
  await nameList(page, "types d'adresse", "Address types");
  await expect(grid.getByText("address_types", { exact: true })).toBeVisible();
  await create.click();
  await expect(grid.getByText("existe déjà : choisissez-la")).toBeVisible();
  await expect(listName).toHaveAttribute("aria-invalid", "true");
  await listName.fill("Origines du contact");
  // The name in English is asked for, since the key comes from it.
  const listEnglish = page.getByLabel("Nom de la liste en anglais", { exact: true });
  await listEnglish.fill("");
  await create.click();
  await expect(listEnglish).toHaveAttribute("aria-invalid", "true");
  await expect(grid.getByText("À remplir.")).toHaveCount(1);
  await listEnglish.fill("Contact sources");
  await grid.getByRole("radio", { name: "Plusieurs" }).check();
  await create.click();

  // The list is there, empty, linked to the field.
  await expect(page.getByRole("heading", { name: "Origines du contact" })).toBeVisible();
  await expect(grid.getByText("Le champ et sa liste sont créés.")).toBeVisible();
  await expect(grid.getByText("contact_sources", { exact: true })).toBeVisible();
  await expect(grid.getByText("Aucune valeur pour le moment.")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Origine du contact Liste" })).toBeVisible();
  await expect(
    diagram.getByRole("button", { name: "Comptes → Origines du contact" }),
  ).toBeVisible();

  const add = async (name: string, english: string, as?: string) => {
    await nameIt(page, name, english);
    if (as) await key.fill(as);
    await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  };
  // One after the other, without leaving.
  await grid.getByRole("button", { name: "Ajouter une valeur" }).click();
  await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
  await add("Salon", "Trade fair");
  await expect(grid.getByText("« Salon » est ajoutée.")).toBeVisible();
  await expect(label).toHaveValue("");
  await expect(label).toBeFocused();
  await add("Site web", "Website", "web");
  await expect(grid.getByText("« Site web » est ajoutée.")).toBeVisible();
  await add("salon", "Trade fair");
  await expect(key).toHaveValue("trade_fair_2");
  await expect(grid.getByText("« Salon » existe déjà dans cette liste.")).toBeVisible();
  await expect(label).toHaveAttribute("aria-invalid", "true");
  await nameIt(page, "Appel", "Phone call");
  await key.fill("trade_fair");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByText("La clé « trade_fair » est déjà prise.")).toBeVisible();
  await expect(key).toHaveAttribute("aria-invalid", "true");
  await key.fill("");
  await expect(key).toHaveValue("phone_call");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByText("« Appel » est ajoutée.")).toBeVisible();
  await grid.getByRole("button", { name: "Fermer" }).click();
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
  expect((await saved()).extended).toEqual({ contact_source: ["trade_fair", "web"] });

  // Renamed: the records follow, and keep the same key.
  await page.goto(`/${company.slug}/objets/account/tables/contact_sources`);
  await expect(grid.getByRole("listitem").first()).toContainText("1 compte");
  await grid.getByRole("button", { name: "Salon" }).click();
  await expect(grid.getByText("trade_fair", { exact: true })).toBeVisible();
  await label.fill("Salon professionnel");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await expect(grid.getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  await grid.getByRole("button", { name: "Retirer" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Retirer" }).click();
  await expect(grid.getByText("« Salon professionnel » est retirée.")).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(
    page.locator("dd", { hasText: "Salon professionnel À changer, Site web" }),
  ).toBeVisible();

  // A single answer is refused while a record has several.
  await page.goto(`/${company.slug}/objets`);
  await diagram.getByRole("button", { name: "Origine du contact Liste" }).click();
  await grid.getByRole("radio", { name: "Une seule" }).check();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("1 fiche a plusieurs valeurs : corrigez-les d'abord.")).toBeVisible();
  await admin.api("PUT", `/accounts/${id}`, {
    version: 2,
    account: { name: "Brasserie", status: "prospect", extended: { contact_source: ["web"] } },
  });
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  expect((await saved()).extended).toEqual({ contact_source: "web" });
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  // The withdrawn one is not offered any more.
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
  await nameIt(page, "Salon");
  await expect(page.getByLabel("Fait partie de")).toHaveValue("top");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByText("« Salon » est ajoutée.")).toBeVisible();
  await grid.getByRole("button", { name: "Fermer" }).click();
  await grid.getByRole("button", { name: "Salon" }).click();
  await grid.getByRole("button", { name: "Ajouter dans Salon" }).click();
  await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
  await nameIt(page, "Paris");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(grid.getByText("« Paris » est ajoutée.")).toBeVisible();
  await grid.getByRole("button", { name: "Fermer" }).click();
  await admin.open(page, "objets/account/tables/origines");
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

test("the lists of the company are found, renamed and deleted", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.api("PUT", "/tenant/cultures", { cultures: ["fr-FR", "en-GB"], culture: "fr-FR" });
  const list = (name: string) => ({ labels: { fr: name }, tree: false });
  const loss = { key: "loss", labels: { fr: "Motif de perte" }, type: "list" };
  const { id } = await addProperty(admin, { ...loss, new_list: list("Motifs de perte") });
  const origin = { key: "origin", labels: { fr: "Origine" }, type: "list" };
  await addProperty(admin, { ...origin, new_list: list("Origines du contact") });
  for (const name of ["Prix", "Délai", "Concurrent"]) {
    await admin.api("POST", "/schemas/lists/motifs_de_perte/values", { labels: { fr: name } });
  }
  const grid = page.locator(".pg");
  const title = (name: string) => page.getByRole("heading", { name, exact: true });
  const label = page.getByLabel("Nom", { exact: true });
  const lists = page.getByRole("navigation", { name: "Listes de valeurs", exact: true });
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  const remove = grid.getByRole("button", { name: "Supprimer" });

  // Used, even by an archived field: it stays.
  await admin.open(page, "objets");
  await opened(page, "Listes de valeurs");
  await expect(lists.getByRole("link")).toHaveText(["Motifs de perte", "Origines du contact"]);
  await lists.getByRole("link", { name: "Motifs de perte" }).click();
  await expect(title("Motifs de perte")).toBeVisible();
  await expect(page.getByRole("region", { name: "Diagramme de l'objet Compte" })).toBeVisible();
  const stays = grid.getByText("La liste reste tant que ce champ existe, même archivé.");
  await expect(stays).toBeVisible();
  await expect(remove).toHaveCount(0);
  const fields = `/schemas/${(await admin.api("PUT", "/schemas/tables/accounts")).id}/fields`;
  await admin.api("POST", `${fields}/${id}/archive`);
  await page.reload();
  await grid.getByRole("button", { name: "Comptes, Motif de perte (archivé)" }).click();
  await expect(title("Motif de perte")).toBeVisible();

  // Its last field goes: the list is still on the left, and beside the object.
  await remove.click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer le champ" }).click();
  await expect(title("Comptes")).toBeVisible();
  await expect(
    grid.getByText("Sa liste « Motifs de perte » reste dans « Listes de valeurs »."),
  ).toBeVisible();
  await lists.getByRole("link", { name: "Motifs de perte Aucun champ" }).click();
  await expect(title("Motifs de perte")).toBeVisible();
  const diagram = page.getByRole("region", { name: /^Diagramme/ });
  await expect(diagram.getByRole("button", { name: "Motifs de perte, Liste de valeurs" })).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Comptes, Objet" })).toBeVisible();
  await expect(grid.getByText("Aucun champ", { exact: true })).toBeVisible();

  // Another name, in both languages.
  await label.fill("origines du contact");
  await save.click();
  await expect(
    grid.getByText("« Origines du contact » existe déjà : choisissez un autre nom."),
  ).toBeVisible();
  await expect(label).toHaveAttribute("aria-invalid", "true");
  await label.fill("Raisons de perte");
  await page.getByLabel("Anglais").fill("Loss reasons");
  await save.click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await expect(title("Raisons de perte")).toBeVisible();
  await expect(lists.getByRole("link", { name: "Raisons de perte" })).toBeVisible();
  await expect(grid.getByText("motifs_de_perte", { exact: true })).toBeVisible();

  // Its values open by their address too.
  await grid.getByRole("button", { name: "Prix" }).click();
  await expect(title("Prix")).toBeVisible();
  await page.reload();
  await grid.getByRole("button", { name: "Raisons de perte" }).click();
  await expect(title("Raisons de perte")).toBeVisible();

  // A field takes it meanwhile.
  const dialog = page.getByRole("dialog");
  await remove.click();
  await expect(dialog).toContainText("Ses 3 valeurs seront supprimées aussi.");
  const late = { ...loss, key: "late", list: "motifs_de_perte" };
  const again = await addProperty(admin, late);
  await dialog.getByRole("button", { name: "Supprimer la liste" }).click();
  await expect(
    dialog.getByText("Un champ utilise cette liste : elle ne peut pas être supprimée."),
  ).toBeVisible();
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await expect(stays).toBeVisible();
  await expect(remove).toHaveCount(0);
  await admin.api("DELETE", `${fields}/${again.id}`);

  await page.reload();
  await remove.click();
  await dialog.getByRole("button", { name: "Supprimer la liste" }).click();
  await expect(title("Comptes")).toBeVisible();
  await expect(grid.getByText("La liste « Raisons de perte » est supprimée.")).toBeVisible();
  await expect(lists.getByRole("link")).toHaveText(["Origines du contact"]);
});

test("a list opens in the object that uses it", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.api("PUT", "/schemas/tables/contacts");
  await admin.api("POST", `/schemas/${id}/fields`, {
    key: "mood",
    labels: { fr: "Humeur" },
    type: "list",
    new_list: { labels: { fr: "Humeurs" } },
  });
  await admin.open(page, "objets");
  await (await opened(page, "Listes de valeurs")).getByRole("link", { name: "Humeurs" }).click();
  await expect(page).toHaveURL(/objets\/contact\/tables\/humeurs$/);
  await expect(page.getByRole("heading", { name: "Humeurs", exact: true })).toBeVisible();
  // Its former address, from another object.
  await page.goto(`/${company.slug}/objets/account/tables/humeurs`);
  await expect(page).toHaveURL(/objets\/contact\/tables\/humeurs$/);
  await page.getByRole("button", { name: "Contacts, Humeur" }).click();
  await expect(page.getByRole("heading", { name: "Contacts → Humeurs" })).toBeVisible();
});

test("settings locked: a list of the company is only read", async ({ page, company }) => {
  const admin = await company.admin();
  const origins = { labels: { fr: "Origines" }, tree: false };
  const field = { key: "origin", labels: { fr: "Origine" }, type: "list", new_list: origins };
  await addProperty(admin, field);
  await page.route("**/api/auth/access/*", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), settings_locked: true } });
  });
  await admin.open(page, "objets/account/tables/origines");
  const grid = page.locator(".pg");
  await expect(
    grid.getByText("Changez la liste dans un environnement de test, puis appliquez-la en production."),
  ).toBeVisible();
  await expect(grid.getByRole("textbox")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Enregistrer", exact: true })).toHaveCount(0);
  await expect(grid.getByRole("link", { name: "Voir les environnements" })).toBeVisible();
});
