import type { Locator, Page } from "@playwright/test";
import { type Company, expect, nameIt, type Person, test } from "./company.ts";
import {
  arrange,
  brewery,
  card,
  information,
  type Json,
  loaded,
  placed,
  section,
  tabs,
  widget,
} from "./screens.ts";

// On a slow computer, a page full of widgets is long to come.
const SLOW = { timeout: 30_000 };

const press = (within: Page | Locator, name: string) =>
  within.getByRole("button", { name, exact: true }).click();
const grid = (page: Page) => page.locator(".pg");
const line = (page: Page, name: string) => grid(page).getByLabel(name, { exact: true });
const subject = (page: Page) => grid(page).locator(".pg-title");
/** Its settings show in the grid. */
const set = (page: Page, name: string) => press(page.locator(".arrange"), `Régler « ${name} »`);
const grip = (page: Page, name: string) =>
  page.locator(".arrange").getByRole("button", { name: `Déplacer « ${name} »` });
const relation = (page: Page, name: string | RegExp) => page.getByRole("treeitem", { name });

async function customize(page: Page) {
  await page.getByRole("link", { name: "Personnaliser la fiche" }).click(SLOW);
  await expect(page.locator(".arrange-bar")).toBeVisible(SLOW);
  await expect(page.locator(".arrange").getByText("Chargement…")).toHaveCount(0, SLOW);
}

async function save(page: Page) {
  await press(page.locator(".arrange-bar"), "Enregistrer");
}

/** Back on the page itself. */
async function saved(page: Page) {
  await save(page);
  await expect(page.locator(".arrange-bar")).toHaveCount(0, SLOW);
  await loaded(page);
}

async function people(claire: Person, account: string, names: [string, string, string][]) {
  for (const [first_name, last_name, job_title] of names) {
    await claire.api("POST", "/contacts", {
      contact: { first_name, last_name },
      account: { account_id: account, job_title },
    });
  }
}

/** A list of contacts, alone in a section, on the page of an account with two contacts. */
async function simple(company: Company, page: Page) {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await people(claire, quai.id, [
    ["Hugo", "Denis", "Comptable"],
    ["Nora", "Petit", "Gérante"],
  ]);
  const definition = { places: { title: information("record.name") } };
  await widget(claire, "Équipe", "list", "contact", definition);
  await lay(claire, [
    { ...section("main", "full", [placed("equipe", ["contacts"])]), name: "Principale" },
  ]);
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  return { claire, quai };
}

async function lay(claire: Person, sections: Json[]) {
  const path = "/widgets/screens/account/layout";
  const { version } = await claire.api<{ version: string | null }>("GET", path);
  await claire.api("PUT", path, { version, sections });
}

test("un administrateur compose la fiche depuis la page de départ", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await people(claire, quai.id, [
    ["Hugo", "Denis", "Comptable"],
    ["Nora", "Petit", "Gérante"],
  ]);
  await claire.open(page, `comptes/${quai.id}`);
  await customize(page);
  await expect(page.getByText("Toute l'entreprise la verra ainsi.")).toBeVisible();
  await expect(page.getByLabel("Voir avec")).toHaveValue(quai.id);

  await press(page, "Ajouter une section");
  await expect(subject(page)).toHaveText("Section sans nom");
  await line(page, "Nom").fill("Principale");
  await line(page, "Largeur").selectOption("Deux tiers");
  await expect(page.getByText("Section vide : elle ne se voit pas sur la fiche.")).toBeVisible();

  // The form, the data, then what to show.
  await press(grid(page), "Widget");
  await expect(grid(page).getByText("Dans « Principale »")).toBeVisible();
  await press(grid(page), "Continuer");
  await expect(grid(page).getByText("Choisissez un widget.")).toBeVisible();
  await page.getByRole("radio", { name: "Liste", exact: true }).check();
  await press(grid(page), "Continuer");
  await press(grid(page), "Continuer");
  await expect(grid(page).getByText("Choisissez un objet.")).toBeVisible();
  await relation(page, /^Contacts/).click();
  await expect(grid(page).getByText("Compte › Contacts")).toBeVisible();
  await expect(grid(page).getByText("Contacts : 2, pour Brasserie du Quai")).toBeVisible();
  await press(grid(page), "Continuer");

  await expect(subject(page)).toHaveText("Contacts");
  // The title of the widget, then that of each line.
  await line(page, "Titre").first().fill("Équipe du compte");
  await press(grid(page), "Terminé");
  await expect(grid(page).getByText("Choisissez ce qui sert de titre à chaque ligne.")).toBeVisible();
  await save(page);
  await expect(page.getByText("Un réglage manque ou ne convient pas.")).toBeVisible();
  await line(page, "Titre").nth(1).selectOption("Nom complet");
  await line(page, "Sous-titre").selectOption("Fonction");
  const team = card(page, "Équipe du compte");
  await expect(team.getByRole("listitem")).toHaveText([/Hugo Denis.*Comptable/, /Nora Petit.*Gérante/]);

  // Nobody else sees anything before it is saved.
  const layout = () => claire.api<{ sections: Json[] }>("GET", "/widgets/screens/account/layout");
  expect(JSON.stringify(await layout())).not.toContain("Principale");
  await saved(page);
  await expect(page).toHaveURL(new RegExp(`/comptes/${quai.id}$`));
  await expect(team).toContainText("Nora Petit");
  await expect(page.getByText("Principale")).toHaveCount(0);
  // Its place stays below for what the modules supply.
  await expect(page.getByRole("heading", { name: "Adresses", exact: true })).toBeVisible();

  // The journal tells what changed, before and after.
  await customize(page);
  await set(page, "Équipe du compte");
  await line(page, "Au plus").fill("1");
  await expect(team.getByRole("listitem")).toHaveCount(1);
  await set(page, "Principale");
  await line(page, "Largeur").selectOption("Moitié");
  await saved(page);
  await claire.open(page, "reglages/evenements");
  const event = page.getByRole("listitem").filter({ hasText: "Équipe du compte" }).first();
  await event.getByRole("button").first().click();
  const change = event.getByRole("row").nth(1);
  await expect(change.getByRole("cell").first()).toContainText("Titre : Nom complet");
  await expect(change.getByRole("cell").first()).not.toContainText("Au plus");
  await expect(change.getByRole("cell").last()).toContainText("Au plus : 1");
  const moved = page.getByRole("listitem").filter({ hasText: "Disposition d'un écran : Modification" }).first();
  await moved.getByRole("button").first().click();
  const cells = moved.getByRole("row").nth(1).getByRole("cell");
  await expect(cells.first()).toContainText("Principale [Deux tiers, Depuis le haut] (Équipe du compte");
  await expect(cells.last()).toContainText("Principale [Moitié, Depuis le haut] (Équipe du compte");
});

test("une section se range en onglets, et les quitte sans rien perdre", async ({ company, page }) => {
  await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await line(page, "Contenu").selectOption("En onglets");
  await expect(tabs(page).getByRole("button", { name: "Régler « Onglet 1 »" })).toBeVisible();
  await expect(card(page, "Équipe")).toBeVisible();

  await press(tabs(page), "Onglet");
  await expect(subject(page)).toHaveText("Nouvel onglet");
  await line(page, "Nom").fill("Suivi");
  await expect(page.getByText("Onglet vide : il ne se voit pas sur la fiche.")).toBeVisible();
  await press(grid(page), "Section");
  await line(page, "Nom").fill("Détail");
  await line(page, "Dans").selectOption("Principale › Onglet 1");
  await expect(page.locator(".arrange").getByRole("button", { name: "Régler « Détail »" })).toBeVisible();
  // The tab opens around what was moved there.
  await expect(card(page, "Équipe")).toBeVisible();
  await saved(page);
  // A tab without anything is not on the page.
  await expect(tabs(page).getByRole("link", { name: "Suivi" })).toHaveCount(0);
  await expect(card(page, "Équipe")).toBeVisible();

  await customize(page);
  await set(page, "Suivi");
  await press(grid(page), "Avant");
  await expect(tabs(page).getByRole("button").first()).toHaveText("Suivi");
  await set(page, "Principale");
  await line(page, "Contenu").selectOption("Depuis le haut");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Le contenu des onglets se suivra");
  await press(dialog, "Annuler");
  await expect(line(page, "Contenu")).toHaveValue("tabs");
  await line(page, "Contenu").selectOption("Depuis le haut");
  await press(dialog, "Mettre à la suite");
  await expect(tabs(page)).toHaveCount(0);
  await expect(card(page, "Équipe")).toBeVisible();
  await expect(page.locator(".arrange").getByRole("button", { name: "Régler « Détail »" })).toBeVisible();
});

test("retirer une section laisse ses widgets dans ceux déjà réglés", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await press(grid(page), "Retirer");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Équipe quitte cette fiche.");
  await press(dialog, "Annuler");
  await expect(card(page, "Équipe")).toBeVisible();
  await press(grid(page), "Retirer");
  await press(dialog, "Retirer la section");
  await expect(card(page, "Équipe")).toHaveCount(0);
  await saved(page);

  await customize(page);
  await press(page, "Ajouter une section");
  // Without anything, nothing is asked.
  await press(grid(page), "Retirer");
  await expect(dialog).toHaveCount(0);
  await press(page, "Ajouter une section");
  await press(grid(page), "Widget");
  await page.getByRole("radio", { name: "Équipe Liste · Sur aucune fiche" }).check();
  await press(grid(page), "Continuer");
  // Several ways lead to contacts: only which one is asked. The rest is already set.
  await expect(subject(page)).toHaveText("Équipe");
  await expect(relation(page, /^Contacts/)).toHaveAttribute("aria-selected", "true");
  await press(grid(page), "Continuer");
  await expect(card(page, "Équipe")).toContainText("Hugo Denis");
  await expect(line(page, "Titre").nth(1)).toHaveValue("information record.name");
  await press(grid(page), "Retirer");

  // One that is nowhere can be deleted for good.
  await press(grid(page), "Widget");
  await page.getByRole("radio", { name: /^Équipe/ }).check();
  await press(grid(page), "Supprimer le widget");
  await press(dialog, "Supprimer le widget");
  await expect(page.getByRole("radio", { name: /^Équipe/ })).toHaveCount(0);
  expect(await claire.api<Json[]>("GET", "/widgets")).toHaveLength(0);
});

test("tout se déplace au clavier et à la souris", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  const note = { places: { information: information("name") } };
  await widget(claire, "Fiche", "details", "account", note);
  await lay(claire, [
    {
      ...section("main", "full", [placed("equipe", ["contacts"]), placed("fiche")]),
      name: "Principale",
    },
    { ...section("next", "full", []), name: "Suite" },
  ]);
  await page.reload();
  await customize(page);
  const names = () => page.locator(".arrange .widget h2");
  await expect(names()).toHaveText(["Équipe", "Fiche"]);
  const told = page.locator('.arrange output[aria-live="assertive"]');

  await grip(page, "Équipe").focus();
  await page.keyboard.press("ArrowDown");
  await expect(told).toHaveText("« Équipe » : place 2 sur 2, dans « Principale ».");
  await expect(names()).toHaveText(["Fiche", "Équipe"]);
  await expect(grip(page, "Équipe")).toBeFocused();
  // Then in the next section.
  await page.keyboard.press("ArrowDown");
  await expect(told).toHaveText("« Équipe » : place 1 sur 1, dans « Suite ».");
  await expect(grip(page, "Équipe")).toBeFocused();
  await expect(page.locator(".arrange-frame", { hasText: "Suite" })).toContainText("Hugo Denis");

  // A section takes all it has, and cannot go in itself.
  await set(page, "Suite");
  await expect(line(page, "Dans").getByRole("option")).toHaveText([
    "Directement sur la fiche",
    /Principale/,
    /.*/,
  ]);
  await expect(line(page, "Dans").getByRole("option", { name: "Suite" })).toHaveCount(0);
  const target = page.locator(".arrange-widget").filter({ has: card(page, "Fiche") });
  await grip(page, "Suite").hover();
  await page.mouse.down();
  await target.hover();
  await target.hover({ position: { x: 200, y: 20 } });
  await expect(page.locator(".drop-before")).toBeVisible();
  await page.mouse.up();
  await expect(told).toContainText("« Suite » : place");
  await expect(told).toContainText("dans « Principale »");
  await expect(
    page.locator(".arrange-frame", { hasText: "Principale" }).first(),
  ).toContainText("Hugo Denis");
  await saved(page);
  await expect(card(page, "Équipe")).toContainText("Hugo Denis");
});

test("l'arbre cherche même dans les branches fermées", async ({ company, page }) => {
  await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await press(grid(page), "Widget");
  await page.getByRole("radio", { name: "Tableau", exact: true }).check();
  await press(grid(page), "Continuer");
  const tree = page.getByRole("tree");
  await expect(relation(page, /^Contacts/)).toHaveCount(1);
  await grid(page).getByLabel("Filtrer").fill("contact");
  await expect(tree.locator("mark").first()).toHaveText("Contact");
  expect(await relation(page, /^Contacts/).count()).toBeGreaterThan(1);
  await expect(grid(page).getByText(/^\d+ chemins$/)).toBeVisible();
  await grid(page).getByLabel("Filtrer").fill("zzz");
  await expect(page.getByText("Aucun objet relié ne correspond.")).toBeVisible();
  await grid(page).getByLabel("Filtrer").fill("");

  await relation(page, /^Contacts/).focus();
  await page.keyboard.press("ArrowRight");
  await expect(relation(page, /^Contacts/)).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("ArrowRight");
  await expect(relation(page, /^Contacts/)).not.toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await expect(relation(page, /^Contacts/)).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await expect(relation(page, /^Contacts/)).toHaveAttribute("aria-expanded", "false");
  await page.keyboard.press("Enter");
  await expect(relation(page, /^Contacts/)).toHaveAttribute("aria-selected", "true");
});

test("un widget change de forme, puis d'objet", async ({ company, page }) => {
  await simple(company, page);
  await customize(page);
  await set(page, "Équipe");
  await line(page, "Forme").selectOption("Chiffre");
  await expect(page.locator(".arrange-widget.selected")).toContainText("Il reste des réglages à faire.");
  // Several records: only what is counted, and never a text.
  await expect(line(page, "Valeur").getByRole("option", { name: "Nombre de fiches" })).toHaveCount(1);
  await expect(line(page, "Valeur").getByRole("option", { name: "Nom complet" })).toHaveCount(0);
  await line(page, "Valeur").selectOption("Nombre de fiches");
  await expect(card(page, "Équipe")).toContainText("2");

  await press(grid(page), "Compte › Contacts");
  await relation(page, /^Comptes du groupe/).click();
  await press(grid(page), "Continuer");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Changer d'objet ?");
  await press(dialog, "Annuler");
  await press(grid(page), "Continuer");
  await press(dialog, "Changer d'objet");
  await expect(line(page, "Valeur")).toHaveValue("");
});

test("un guard se crée en chemin sans rien perdre", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await line(page, "Nom").fill("Les gens");
  await set(page, "Équipe");
  await line(page, "Sous-titre").selectOption("Fonction");
  const only = grid(page).locator(".pg-line", { hasText: "Seulement si" });
  await press(only, "Nouveau guard");

  await expect(page.getByText("vous reviendrez à « Équipe »")).toBeVisible(SLOW);
  await page.reload();
  await nameIt(page, "Prénom Nora");
  await press(page, "Condition sur : contact");
  await page.getByLabel("Information", { exact: true }).selectOption("Prénom");
  await page.getByLabel("Valeur", { exact: true }).fill("Nora");
  await press(page, "Créer et revenir");

  // All is as it was, with the guard, and the page follows.
  await expect(subject(page)).toHaveText("Équipe", SLOW);
  await expect(only.getByRole("combobox")).toHaveValue("prenom_nora");
  await expect(only).toContainText("1 sur 2.");
  await expect(line(page, "Sous-titre").locator("option:checked")).toHaveText("Fonction");
  await expect(card(page, "Équipe").getByRole("listitem")).toHaveText([/Nora Petit.*Gérante/]);
  await expect(page.locator(".arrange").getByRole("button", { name: "Régler « Les gens »" })).toBeVisible();

  // Given up: the previous one is still chosen.
  await press(only, "Nouveau guard");
  await expect(page.getByText("vous reviendrez à « Équipe »")).toBeVisible(SLOW);
  await page.getByRole("link", { name: "Annuler" }).or(page.getByRole("button", { name: "Annuler" })).click();
  await expect(subject(page)).toHaveText("Équipe", SLOW);
  await expect(only.getByRole("combobox")).toHaveValue("prenom_nora");
  await press(only, "Voir le guard");
  await expect(page.getByText("Vous réglez « Équipe ».")).toBeVisible(SLOW);
  await page.goBack();
  await expect(only.getByRole("combobox")).toHaveValue("prenom_nora", SLOW);

  // The same for when it shows.
  const when = grid(page).locator(".pg-line", { hasText: "Si la fiche" });
  await expect(when.getByRole("combobox")).toHaveValue("");
  await saved(page);
  await expect(card(page, "Équipe").getByRole("listitem")).toHaveCount(1);
  const [guard] = await claire.api<{ used_by: { object: string }[] }[]>("GET", "/guards");
  expect(guard?.used_by).toMatchObject([{ object: "widget" }]);
});

test("sans le droit de créer un guard, on choisit parmi ceux qui existent", async ({
  company,
  page: hers,
  browser,
  baseURL,
}) => {
  const { claire, quai } = await simple(company, hers);
  const page = await (await browser.newContext(baseURL ? { baseURL } : {})).newPage();
  const definition = {
    matching: "all",
    conditions: [{ type: "field", field: "first_name", is: "filled" }],
  };
  const guard = { labels: { fr: "Avec un prénom" }, object: "contact", definition };
  await claire.api("POST", "/guards", guard);
  const rights = ["accounts.read", "contacts.read", "schemas.write"];
  const paul = await company.member(claire, "Paul Renaud", rights);
  await paul.open(page, `comptes/${quai.id}`);
  await customize(page);
  await set(page, "Équipe");
  await expect(line(page, "Seulement si")).toBeVisible();
  await expect(page.getByRole("button", { name: "Nouveau guard" })).toHaveCount(0);
  await line(page, "Seulement si").selectOption("Avec un prénom");
  await saved(page);
  await expect(paul.api("POST", "/guards", { ...guard, labels: { fr: "Autre" } })).rejects.toThrow(
    /guards\.write/,
  );
});

test("personnaliser demande le droit, et des réglages ouverts", async ({
  company,
  page,
  browser,
  baseURL,
}) => {
  const { claire, quai } = await simple(company, page);
  const other = await (await browser.newContext(baseURL ? { baseURL } : {})).newPage();
  const lea = await company.member(claire, "Léa Simon", ["accounts.read", "contacts.read"]);
  await lea.open(other, `comptes/${quai.id}`);
  await loaded(other);
  await expect(other.getByText("Personnaliser la fiche")).toHaveCount(0);
  await lea.open(other, "personnaliser/account");
  await expect(other.getByText("Lecture seule").first()).toBeVisible(SLOW);
  await expect(other.locator(".arrange-bar")).toHaveCount(0);

  company.sql("UPDATE kernel.settings_lock SET locked = true");
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  await expect(page.getByRole("button", { name: "Personnaliser la fiche" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await expect(page.getByRole("link", { name: "Voir les environnements" })).toBeVisible();
});

test("deux administrateurs ne s'écrasent pas", async ({ company, page }) => {
  const { claire, quai } = await simple(company, page);
  const paul = await company.member(claire, "Paul Renaud", [
    "accounts.read",
    "contacts.read",
    "schemas.write",
  ]);
  await customize(page);
  await set(page, "Principale");
  await line(page, "Nom").fill("À moi");
  await lay(paul, [
    { ...section("main", "full", [placed("equipe", ["contacts"])]), name: "De Paul" },
  ]);
  await save(page);
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Paul Renaud vient de changer cette fiche");
  await press(dialog, "Rester ici");
  await expect(line(page, "Nom")).toHaveValue("À moi");
  await save(page);
  await press(dialog, "Voir sa version");
  await expect(page.locator(".arrange").getByRole("button", { name: "Régler « De Paul »" })).toBeVisible(SLOW);
  await set(page, "De Paul");
  await line(page, "Nom").fill("À nous deux");
  await saved(page);
  await expect(page).toHaveURL(new RegExp(quai.id));
});

test("la page se voit avec une autre fiche", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  const port = await claire.account("Brasserie du Port");
  await people(claire, port.id, [["Lina", "Roche", "Cuisine"]]);
  await customize(page);
  await page.getByLabel("Voir avec").selectOption("Brasserie du Port");
  await expect(card(page, "Équipe").getByRole("listitem")).toHaveText([/Lina Roche/]);
  await page.getByLabel("Voir avec").selectOption("Une autre fiche…");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("searchbox").fill("quai");
  await expect(dialog.getByRole("listitem")).toHaveCount(1);
  await press(dialog, "Brasserie du Quai");
  await expect(card(page, "Équipe").getByRole("listitem")).toHaveCount(2);
  // Only an example: there is nothing to save.
  await page.locator(".arrange-bar").getByRole("link", { name: "Annuler" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
});

test("partir sans enregistrer demande confirmation", async ({ company, page }) => {
  await simple(company, page);
  await customize(page);
  await page.locator(".arrange-bar").getByRole("link", { name: "Annuler" }).click();
  await loaded(page);

  await customize(page);
  await set(page, "Principale");
  await line(page, "Nom").fill("Autre");
  await page.locator(".arrange-bar").getByRole("link", { name: "Annuler" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Vos changements sur la fiche seront perdus.");
  await press(dialog, "Continuer à personnaliser");
  await expect(line(page, "Nom")).toHaveValue("Autre");
  await page.locator(".arrange-bar").getByRole("link", { name: "Annuler" }).click();
  await press(dialog, "Quitter");
  await loaded(page);
});

test("la fiche de départ revient sans supprimer de widget", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await customize(page);
  await press(page, "Revenir à la fiche de départ");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Aucun widget n'est supprimé");
  await press(dialog, "Revenir à la fiche de départ");
  await expect(page.getByText("La fiche a repris son rangement d'origine.")).toBeVisible(SLOW);
  await expect(card(page, "Équipe")).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
  expect(await claire.api<Json[]>("GET", "/widgets")).toHaveLength(1);
  await press(page, "Ajouter une section");
  await press(grid(page), "Widget");
  await expect(page.getByRole("radio", { name: "Équipe Liste · Sur aucune fiche" })).toBeVisible();
});

test("changer un widget qui sert ailleurs demande confirmation", async ({ company, page }) => {
  await simple(company, page);
  // No other screen can be arranged yet.
  const other = { object: "screen_layout", id: "other", labels: { fr: "Fiche d'un contact" } };
  await page.route("**/api/widgets", async (route) => {
    const response = await route.fetch();
    const widgets = (await response.json()) as { used_by: Json[] }[];
    const json = widgets.map((one) => ({ ...one, used_by: [...one.used_by, other] }));
    return route.fulfill({ response, json });
  });
  await customize(page);
  await set(page, "Équipe");
  await line(page, "Titre").first().fill("Les gens");
  await save(page);
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Changer « Les gens » partout ?");
  await expect(dialog).toContainText("Fiche d'un contact");
  await press(dialog, "Annuler");
  await expect(line(page, "Titre").first()).toHaveValue("Les gens");
  await save(page);
  await press(dialog, "Changer partout");
  await expect(card(page, "Les gens")).toBeVisible(SLOW);
  await expect(page.locator(".arrange-bar")).toHaveCount(0);
});

test("les étapes se règlent, avec l'onglet que chacune ouvre", async ({ company, page }) => {
  const claire = await company.admin();
  await arrange(claire);
  const quai = await brewery(claire);
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  await customize(page);
  await set(page, "Ouverture du compte");
  await press(grid(page), "Ajouter une étape");
  await line(page, "Étape 6").fill("Adresse du site");
  await line(page, "Faite si").last().selectOption("Premier devis");
  await expect(line(page, "Ouvre l'onglet").first().locator("option:checked")).toHaveText("Historique");
  await line(page, "Ouvre l'onglet").first().selectOption("Groupe");
  await line(page, "Ouvre l'onglet").nth(1).selectOption("Historique");
  await expect(card(page, "Ouverture du compte")).toContainText("Adresse du site");
  await saved(page);
  const rail = page.getByRole("list", { name: "Ouverture du compte" });
  await expect(rail.getByRole("listitem")).toHaveCount(6);
  await rail.getByRole("button", { name: "Contact principal" }).click();
  await expect(tabs(page).getByRole("link", { name: "Historique" })).toBeFocused();
});
