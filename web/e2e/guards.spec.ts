import type { Locator, Page } from "@playwright/test";
import { addProperty, expect, nameIt, test } from "./company.ts";
import {
  filled,
  guard,
  information,
  layoutOf,
  loaded,
  placed,
  section,
  tab,
  widget,
} from "./screens.ts";
import { opened } from "./families.ts";

const add = (page: Page | Locator, name: string) =>
  page.getByRole("button", { name, exact: true }).click();

test("an administrator names conditions, and sees who meets them", async ({ page, company }) => {
  const claire = await company.admin();
  const commerce = await claire.industry("Commerce");
  const food = await claire.industry("Restauration", commerce.id);
  const quai = await claire.account("Brasserie du Quai", { status: "customer", industry: food.key });
  await claire.account("Garage des Dunes", { status: "customer" });
  await claire.account("Atelier Morel");
  const contact = { contact: { last_name: "Riou" }, account: { account_id: quai.id } };
  await claire.api("POST", "/contacts", contact);

  // Among the objects.
  await claire.open(page, "objets");
  const guards = await opened(page, "Guards");
  await expect(guards.getByText("Un guard est une condition qui a un nom.")).toBeVisible();
  await guards.getByRole("link", { name: "Nouveau guard" }).click();
  await nameIt(page, "Client restaurateur");
  await expect(page.getByText("Quand est-il rempli ?")).toBeVisible();
  await expect(page.getByText("Complétez les conditions")).toBeVisible();
  await add(page, "Créer le guard");
  await expect(page.getByText("Ajoutez au moins une condition.").first()).toBeVisible();
  const information = page.getByLabel("Information", { exact: true });
  const comparison = page.getByLabel("Comparaison");
  const value = page.getByLabel("Valeur", { exact: true });
  await add(page, "Condition sur : compte");
  await information.selectOption("Statut");
  await value.selectOption("Client");
  await expect(page.getByText("2 sur 3")).toBeVisible();
  await add(page, "Condition sur : compte");
  await information.nth(1).selectOption("Secteur");
  await comparison.nth(1).selectOption("est dans");
  await value.nth(1).selectOption("Commerce");
  await expect(page.getByText("1 sur 3")).toBeVisible();

  // On what the account is related to, tried on one of them.
  await add(page, "Condition sur un objet relié");
  const related = page.getByRole("group", { name: "Objet relié" });
  await related.getByLabel("Relation").selectOption("Contacts");
  await add(related, "Condition sur : contact");
  await related.getByLabel("Information", { exact: true }).selectOption("E-mails");
  await related.getByLabel("Comparaison").selectOption("est rempli");
  await expect(page.getByText("0 sur 3")).toBeVisible();
  await page.getByRole("button", { name: "Brasserie du Quai" }).click();
  const grid = page.locator(".pg");
  await expect(grid.getByText("✕ Pas rempli")).toBeVisible();
  // Each condition tells its own answer.
  const marks = page.locator(".guards-center .guard-mark");
  await expect(marks).toHaveText([/^Rempli$/, /^Rempli$/, /Pas rempli$/]);
  await expect(page.getByText("1 fiche reliée, dont 0 qui remplit")).toBeVisible();

  // The conditions inside are about contacts: another relation clears them.
  await related.getByLabel("Relation").selectOption("Compte parent");
  await page.getByRole("dialog").getByRole("button", { name: "Changer" }).click();
  await expect(related.getByLabel("Comparaison")).toHaveCount(0);
  await related.getByLabel("Relation").selectOption("Contacts");
  await expect(grid.getByText("✓ Rempli")).toBeVisible();

  await add(page, "Créer le guard");
  await expect(page).toHaveURL(/objets\/guards\/[0-9a-f-]{36}$/);
  await expect(grid.getByRole("heading", { name: "Client restaurateur" })).toBeVisible();
  await expect(page.getByText("Aucun usage")).toBeVisible();
  await page.getByRole("link", { name: "Les voir" }).click();
  await expect(page.getByText("Guard : Client restaurateur")).toBeVisible();
  await expect(page.locator("tbody tr")).toHaveCount(1);
  await add(page, "Retirer Guard : Client restaurateur");
  await expect(page.locator("tbody tr")).toHaveCount(3);

  // An industry that it names is never erased. Withdrawn, it still counts for the guard.
  const refused = await page.request.delete(`/api/accounts/industries/${commerce.id}`, {
    headers: { authorization: `Bearer ${claire.token}`, "x-tenant": company.id },
  });
  expect(refused.status()).toBe(405);
  await claire.api("POST", `/accounts/industries/${commerce.id}/archive`);

  await claire.open(page, "objets/guards");
  const line = page.locator(".guards-center").getByRole("listitem").filter({ hasText: "Client restaurateur" });
  await expect(line).toContainText(
    "Statut est Client et Secteur est dans Commerce et a au moins un : Contacts",
  );
  // The whole line opens it.
  await line.click();
  await add(page, "Supprimer");
  await add(page.getByRole("dialog"), "Supprimer le guard");
  await expect(page.getByRole("heading", { name: "Aucun guard" })).toBeVisible();
});

test("a guard compares a record with another one", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.account("Brasserie du Quai");
  await claire.open(page, "objets/guards/nouveau");
  await nameIt(page, "Même statut");
  const other = page.getByLabel("Comparer avec une autre fiche");
  const trial = page.getByRole("searchbox", { name: "Chercher : compte" });
  await expect(trial).toBeVisible();
  // Nothing can be tried without the other record, and it can be again.
  for (const type of ["Compte", "Contact"]) {
    await other.selectOption(type);
    await expect(page.getByText("Ces conditions dépendent d'une autre fiche")).toBeVisible();
    await expect(trial).toHaveCount(0);
  }
  await other.selectOption("Non");
  await expect(trial).toBeVisible();

  await other.selectOption("Compte");
  await add(page, "Condition sur : compte");
  await page.getByLabel("Information", { exact: true }).selectOption("Statut");
  await page.getByLabel("Comparer à").selectOption("l'autre fiche");
  await page.getByLabel("Information de l'autre fiche").selectOption("Statut");
  await add(page, "Créer le guard");
  await expect(page).toHaveURL(/guards\/[0-9a-f-]{36}$/);
  await expect(page.getByText("Ces conditions dépendent d'une autre fiche")).toBeVisible();
  await page.reload();
  await expect(page.getByLabel("Comparer à")).toHaveValue("other");
});

test("a linked table is reached, its countries by name", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.open(page, "objets/guards/nouveau");
  await nameIt(page, "En France");
  await add(page, "Condition sur un objet relié");
  const related = page.getByRole("group", { name: "Objet relié" });
  await related.getByLabel("Relation").selectOption("Adresses");
  await add(related, "Condition sur : adresse");
  await related.getByLabel("Information", { exact: true }).selectOption("Pays");
  await add(page, "Créer le guard");
  await expect(related.getByText("Choisissez une valeur.")).toBeVisible();
  await related.getByLabel("Valeur", { exact: true }).selectOption("France");
  await add(page, "Créer le guard");
  await expect(page).toHaveURL(/guards\/[0-9a-f-]{36}$/);
  await claire.open(page, "objets/guards");
  await expect(page.getByText("a au moins un : Adresses (Pays est France)")).toBeVisible();

  // The journal tells names too.
  await claire.open(page, "reglages/evenements");
  await page.getByRole("button", { name: /Voir le détail.*[Gg]uard/ }).first().click();
  await expect(page.getByText("a au moins un : Adresses (Pays est France)")).toBeVisible();
});

test("a condition tells whether capital letters matter", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.account("Brasserie du Quai");
  await claire.open(page, "objets/guards/nouveau");
  await nameIt(page, "Quai");
  await add(page, "Condition sur : compte");
  await page.getByLabel("Information", { exact: true }).selectOption("Nom");
  await page.getByLabel("Comparaison").selectOption("contient");
  await page.getByLabel("Valeur", { exact: true }).fill("quai");
  await expect(page.getByText("1 sur 1")).toBeVisible();
  const cased = page.getByLabel("Respecter les majuscules");
  await cased.check();
  await expect(page.getByText("0 sur 1")).toBeVisible();
  await add(page, "Créer le guard");
  await expect(page).toHaveURL(/guards\/[0-9a-f-]{36}$/);
  await page.reload();
  await expect(cased).toBeChecked();
  await page.getByLabel("Comparaison").selectOption("est rempli");
  await expect(cased).toHaveCount(0);
  // This text or that one.
  await page.getByLabel("Comparaison").selectOption("est parmi");
  const value = page.getByLabel("Valeur", { exact: true });
  await value.first().fill("Atelier Morel");
  await value.nth(1).fill("brasserie du quai");
  await expect(value).toHaveCount(3);
  await cased.uncheck();
  await expect(page.getByText("1 sur 1")).toBeVisible();
  // Accents are asked for apart.
  await value.nth(1).fill("brassérie du quai");
  await expect(page.getByText("1 sur 1")).toBeVisible();
  await page.getByLabel("Respecter les accents").check();
  await expect(page.getByText("0 sur 1")).toBeVisible();
});

test("a role lets someone make guards", async ({ page, browser, baseURL, company }) => {
  const claire = await company.admin();
  await claire.account("Brasserie du Quai");
  const hugo = await company.member(claire, "Hugo Lenoir", ["accounts.read", "guards.write"]);
  const lea = await company.member(claire, "Léa Martin", ["accounts.read"]);
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const reader = await context.newPage();
  await lea.open(reader, "objets/guards");
  await expect(reader.getByText("Lecture seule").first()).toBeVisible();
  await expect(reader.getByRole("link", { name: "Nouveau guard" })).toHaveCount(0);
  await context.close();
  await hugo.open(page, "objets/guards/nouveau");
  await nameIt(page, "Quai");
  await add(page, "Condition sur : compte");
  await page.getByLabel("Information", { exact: true }).selectOption("Nom");
  await page.getByLabel("Comparaison").selectOption("est rempli");
  await add(page, "Créer le guard");
  await expect(page).toHaveURL(/guards\/[0-9a-f-]{36}$/);
});

test("what a guard relies on is archived, not deleted", async ({ page, company }) => {
  const claire = await company.admin();
  await addProperty(claire, { key: "staff", type: "number", labels: { fr: "Effectif" } });
  const field = { type: "field", field: "extended.staff", is: "filled" };
  const definition = { matching: "all", conditions: [field] };
  const guard = { labels: { fr: "Grand compte" }, object: "account", definition };
  await claire.api("POST", "/guards", guard);
  await claire.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  await diagram.getByRole("button", { name: /^Effectif/ }).click();
  await add(page, "Supprimer");
  const dialog = page.getByRole("dialog");
  await add(dialog, "Supprimer le champ");
  await expect(dialog.getByText("« Effectif » ne peut pas être supprimé")).toBeVisible();
  await expect(dialog.getByRole("link", { name: "Grand compte" })).toBeVisible();
  await add(dialog, "Archiver");
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".pg").getByRole("button", { name: "Restaurer" })).toBeVisible();
});

test("changing a guard that is used asks first, and tells where", async ({ page, company }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await claire.account("Atelier Morel");
  await guard(claire, "Nommé", filled("name"));
  const [{ id } = { id: "" }] = await claire.api<{ id: string }[]>("GET", "/guards");
  await widget(claire, "Filiales", "list", "account", {
    places: { title: information("name") },
    guard: "nomme",
  });
  await widget(claire, "Statut", "details", "account", {
    places: { information: information("status") },
  });
  const inTab = tab("one", "Suivi", [section("s", "full", [placed("statut")])], { guard: "nomme" });
  const other = tab("two", "Autre", [section("o", "full", [placed("statut", [], { key: "again" })])]);
  const children = section("top", "full", [placed("filiales", ["children"])]);
  const layout = [children, { key: "t", width: "full", arrangement: "tabs", tabs: [other, inTab] }];
  await claire.api("PUT", "/widgets/screens/account/layout", layoutOf(layout));
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  await expect(page.getByRole("link", { name: "Suivi" })).toBeVisible();

  await claire.open(page, `objets/guards/${id}`);
  await page.getByLabel("Information", { exact: true }).selectOption("Statut");
  await page.getByLabel("Valeur", { exact: true }).selectOption("Client");
  await add(page, "Enregistrer");
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("2 fiches le remplissaient, 1 le remplira.")).toBeVisible();
  // A widget, and the screen that has the tab.
  await expect(dialog.getByText("Filiales")).toBeVisible();
  await expect(dialog.getByText("Fiche d'un compte")).toBeVisible();
  await add(dialog, "Changer le guard");
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await add(page, "Supprimer");
  await expect(dialog.getByText("Choisissez un autre guard à cet endroit")).toBeVisible();
  await expect(dialog.getByText("Filiales")).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Supprimer le guard" })).toHaveCount(0);
  await expect(claire.api("DELETE", `/guards/${id}`)).rejects.toThrow(/used/);
});

test("what is wrong is told where it is", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.open(page, "objets/guards/nouveau");
  await nameIt(page, "Essai");
  await add(page, "Condition sur : compte");
  await add(page, "Groupe");
  await add(page, "Créer le guard");
  await expect(page.getByText("Choisissez une valeur.")).toHaveCount(1);
  await page.getByLabel("Valeur", { exact: true }).first().fill("a");
  await add(page, "Créer le guard");
  const group = page.getByRole("group", { name: "Groupe de conditions" }).nth(1);
  await expect(group.getByText("Choisissez une valeur.")).toBeVisible();
  await page.getByRole("link", { name: "Comptes" }).first().click();
  await add(page.getByRole("dialog"), "Continuer la saisie");
  await expect(group).toBeVisible();
});

test("a guard made on the way leads back", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.open(page, "objets/guards/nouveau?pour=contact&retour=comptes&depuis=Restaurateur");
  await expect(page.getByText("vous reviendrez à « Restaurateur »")).toBeVisible();
  await expect(page.locator(".pg-line", { hasText: "Porte sur" })).toContainText("Contact");
  await page.reload();
  await expect(page.getByText("vous reviendrez à « Restaurateur »")).toBeVisible();
  await nameIt(page, "Sans e-mail");
  await add(page, "Condition sur : contact");
  await page.getByLabel("Information", { exact: true }).selectOption("E-mails");
  await page.getByLabel("Comparaison").selectOption("est vide");
  await add(page, "Créer et revenir");
  await expect(page).toHaveURL(/\/comptes$/);
  expect(await page.evaluate(() => history.state.usr)).toMatchObject({ guard: expect.any(String) });
});

test("the others only read the guards", async ({ page, company }) => {
  const claire = await company.admin();
  const definition = { matching: "all", conditions: [{ type: "field", field: "name", is: "filled" }] };
  const guard = { labels: { fr: "Nommé" }, object: "account", definition };
  await claire.api("POST", "/guards", guard);
  const marc = await company.member(claire, "Marc Delage", ["accounts.read"]);
  await marc.open(page, "objets/guards");
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Nouveau guard" })).toBeDisabled();
  await page.locator(".guards-center").getByRole("link", { name: "Nommé" }).click();
  await expect(page.getByLabel("Comparaison")).toBeDisabled();
  await expect(page.getByRole("button", { name: "Enregistrer" })).toHaveCount(0);
});

test("a field added to the link with a contact is in a condition, then kept", async ({ page, company }) => {
  const claire = await company.admin();
  const { id: schema } = await claire.api("PUT", "/schemas/tables/contacts.links");
  const influence = await claire.api("POST", `/schemas/${schema}/fields`, {
    key: "influence",
    labels: { fr: "Influence" },
    type: "number",
  });
  const quai = await claire.account("Brasserie du Quai");
  await claire.account("Garage des Dunes");
  const link = { account_id: quai.id, extended: { influence: 8 } };
  await claire.api("POST", "/contacts", { contact: { last_name: "Riou" }, account: link });

  await claire.open(page, "objets/guards/nouveau");
  await nameIt(page, "Bien introduit", "Well connected");
  await add(page, "Condition sur un objet relié");
  const related = page.getByRole("group", { name: "Objet relié", exact: true });
  await related.getByLabel("Relation", { exact: true }).selectOption("Contacts");
  await add(related, "Condition sur : contact");
  await related.getByLabel("Information", { exact: true }).selectOption("Influence");
  await related.getByLabel("Comparaison", { exact: true }).selectOption("est supérieur à");
  await related.getByLabel("Valeur", { exact: true }).fill("5");
  await expect(page.getByText("1 sur 2", { exact: true })).toBeVisible();
  await add(page, "Créer le guard");
  await expect(page).toHaveURL(/guards\/[0-9a-f-]{36}$/);

  // Beside the conditions, the panel is hidden and shown as beside the diagram.
  const grid = page.locator(".pg");
  await add(page, "Masquer la grille");
  await expect(grid).toBeHidden();
  await add(page, "Afficher la grille");
  await expect(grid.getByText("well_connected", { exact: true })).toBeVisible();

  const path = `/api/schemas/${schema}/fields/${influence.id}`;
  const refused = await page.request.delete(path, {
    headers: { authorization: `Bearer ${claire.token}`, "x-tenant": company.id },
  });
  expect(await refused.json()).toMatchObject({ error: { reason: "setting_used" } });
});

test("settings locked: a guard is only read, and still tried", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.account("Brasserie du Quai", { status: "customer" });
  await claire.account("Garage des Dunes");
  const field = { type: "field", field: "status", is: "is", value: "customer" };
  const definition = { matching: "all", conditions: [field] };
  const guard = { labels: { fr: "Client en activité" }, object: "account", definition };
  await claire.api("POST", "/guards", guard);
  company.sql("UPDATE kernel.settings_lock SET locked = true");
  await claire.open(page, "objets/guards");
  await expect(page.getByText("Ils ne se modifient plus en production")).toBeVisible();
  await expect(page.getByRole("button", { name: "Nouveau guard", exact: true })).toBeDisabled();
  await page.locator(".guards-center").getByRole("link", { name: "Client en activité", exact: true }).click();
  const grid = page.locator(".pg");
  await expect(grid.getByRole("link", { name: "Voir les environnements", exact: true })).toBeVisible();
  await expect(page.getByLabel("Valeur", { exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Enregistrer", exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Supprimer", exact: true })).toHaveCount(0);
  await expect(grid.getByText("1 sur 2", { exact: true })).toBeVisible();
  await grid.getByRole("button", { name: "Garage des Dunes", exact: true }).click();
  await expect(grid.getByText("✕ Pas rempli", { exact: true })).toBeVisible();
  await expect(page.locator(".guards-center .guard-mark")).toHaveText([/Pas rempli$/]);
  await grid.getByRole("link", { name: "Les voir", exact: true }).click();
  await expect(page.locator("tbody tr")).toHaveCount(1);
});

test("on a phone, the panel is below the conditions", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.account("Brasserie du Quai");
  const field = { type: "field", field: "country", is: "is", value: "FR" };
  const related = { type: "related", relation: "addresses", quantity: "none", matching: "all", conditions: [field] };
  const name = { type: "field", field: "name", is: "contains", value: "quai", case_sensitive: true };
  const definition = { matching: "all", conditions: [name, related] };
  const guard = { labels: { fr: "Sans adresse en France" }, object: "account", definition };
  await claire.api("POST", "/guards", guard);
  await page.setViewportSize({ width: 390, height: 844 });
  const wide = () => page.evaluate(() => document.documentElement.scrollWidth);
  await claire.open(page, "objets/guards");
  await page.locator(".guards-center").getByRole("link", { name: "Sans adresse en France", exact: true }).click();
  const center = page.locator(".guards-center");
  await expect(center.getByLabel("Relation", { exact: true })).toBeVisible();
  expect(await wide()).toBe(390);
  const grid = page.locator(".pg");
  const top = async (part: typeof grid) => (await part.boundingBox())!.y;
  expect(await top(grid)).toBeGreaterThan(await top(center));
  await center.getByLabel("Respecter les majuscules").uncheck();
  await expect(grid.getByText("1 sur 1", { exact: true })).toBeVisible();
  await grid.getByRole("button", { name: "Brasserie du Quai", exact: true }).click();
  await expect(grid.getByText("✓ Rempli", { exact: true })).toBeVisible();
  expect(await wide()).toBe(390);
});
