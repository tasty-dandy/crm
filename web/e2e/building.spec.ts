/** Building widgets in « Modules », then placing them on a page. */
import type { Page } from "@playwright/test";
import { expect, nameIt, type Person, test, act, addIn } from "./company.ts";
import {
  arrange,
  brewery,
  card,
  count,
  customize,
  grid,
  information,
  type Json,
  layoutOf,
  line,
  loaded,
  people,
  placed,
  press,
  saved,
  section,
  set,
  simple,
  SLOW,
  subject,
  widget,
} from "./screens.ts";
import { opened } from "./families.ts";

const its = (page: Page) => page.getByRole("navigation", { name: "Widgets", exact: true });
const preview = (page: Page) => page.locator(".building .arrange-widget");
const pick = (page: Page, name: string) => page.getByRole("radio", { name, exact: true }).check();

/** The settings of a widget, from « Modules ». */
async function openWidget(claire: Person, page: Page, name: string) {
  await claire.open(page, "objets");
  await (await opened(page, "Widgets")).getByRole("link", { name, exact: true }).click(SLOW);
  await expect(subject(page)).toHaveText(name, SLOW);
}

test("choisir une forme montre à quoi elle ressemble", async ({ company, page }) => {
  const claire = await company.admin();
  await claire.open(page, "objets/widgets/nouveau");
  const example = page.getByRole("figure", { name: "Exemple de widget" });
  await expect(page.locator(".building")).toContainText("Un widget montre des données");
  await expect(example).toHaveCount(0);
  for (const [form, text] of [
    ["Chiffre", "Nouvelles affaires"],
    ["Informations", "Signature prévue"],
    ["Liste", "Rénovation du siège"],
    ["Tableau", "Maison Belva"],
    ["Barres", "Montant par étape"],
    ["Chronologie", "Rendez-vous"],
    ["Étapes", "Négociation"],
  ] as const) {
    await pick(page, form);
    await expect(example).toContainText(text);
    await expect(example).toContainText("données inventées");
  }
  // It stays while the object is chosen.
  await press(grid(page), "Continuer");
  await expect(subject(page)).toBeFocused();
  await expect(example).toContainText("Négociation");
});

test("un widget se construit en trois étapes, sans choisir de fiche", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await people(claire, quai.id, [
    ["Hugo", "Denis", "Comptable"],
    ["Nora", "Petit", "Gérante"],
  ]);
  await claire.open(page, "objets");
  await opened(page, "Widgets");
  await expect(its(page)).toContainText("Un widget montre des données sur une fiche ou une page.");
  await its(page).getByRole("link", { name: "Nouveau widget" }).click();

  await press(grid(page), "Continuer");
  await expect(grid(page).getByText("Choisissez une forme.")).toBeVisible();
  await pick(page, "Liste");
  await press(grid(page), "Continuer");
  await expect(grid(page).getByText("Vous ne choisissez pas encore la fiche")).toBeVisible();
  await expect(subject(page)).toBeFocused();
  await press(grid(page), "Continuer");
  await expect(grid(page).getByText("Choisissez un objet.")).toBeVisible();
  // Back, the form is still chosen.
  await press(grid(page), "Retour");
  await expect(page.getByRole("radio", { name: "Liste", exact: true })).toBeChecked();
  await press(grid(page), "Continuer");
  await pick(page, "Contact");
  await press(grid(page), "Continuer");

  await expect(line(page, "Nom")).toHaveValue("Contacts");
  const key = grid(page).locator(".pg-line", { hasText: /^Clé/ });
  await expect(key).toContainText("contacts");
  // Another name asks for the one in English again.
  await line(page, "Nom").fill("Équipe du compte");
  await expect(line(page, "Nom en anglais")).toHaveValue("");
  await line(page, "Nom en anglais").fill("Account team");
  await expect(key).toContainText("account_team");
  await expect(preview(page)).toContainText("Il reste des réglages à faire.");
  await press(grid(page), "Créer le widget");
  await expect(
    grid(page).getByText("Choisissez ce qui sert de titre à chaque ligne."),
  ).toBeVisible();
  await line(page, "Titre").selectOption("Nom complet");
  await line(page, "Sous-titre").selectOption("Fonction");
  // With real records, as on a page.
  await expect(page.getByLabel("Aperçu avec")).toHaveValue(quai.id);
  await expect(preview(page).getByRole("listitem")).toHaveText([
    /Hugo Denis.*Comptable/,
    /Nora Petit.*Gérante/,
  ]);
  await press(grid(page), "Créer le widget");

  await expect(subject(page)).toHaveText("Équipe du compte", SLOW);
  await expect(grid(page).getByText("Le widget est créé.")).toBeVisible();
  await expect(grid(page).getByText("Il n'est sur aucune fiche.")).toBeVisible();
  await expect(grid(page).getByText(/^Widget ajouté par /)).toBeVisible();
  const mine = its(page).getByRole("link", { name: "Équipe du compte" });
  await expect(mine).toHaveAttribute("aria-current", "true");
  const [made] = await claire.api<{ key: string }[]>("GET", "/widgets");
  expect(made?.key).toBe("account_team");
});

test("une adresse ouverte juste après la création d'un widget se charge", async ({ company, page }) => {
  const claire = await company.admin();
  await claire.open(page, "objets/widgets/nouveau");
  await pick(page, "Chiffre");
  await press(grid(page), "Continuer");
  await pick(page, "Contact");
  await press(grid(page), "Continuer");
  await line(page, "Nom").fill("Effectif");
  await line(page, "Nom en anglais").fill("Headcount");
  await line(page, "Valeur").selectOption("Nombre de fiches");
  // The widget is in the list, but its editor still waits for the guards
  // before it goes back over its steps: it does while the address is loading.
  let ask = () => {};
  const asked = new Promise<void>((resolve) => (ask = resolve));
  await page.route(/\/api\/guards/, async (route) => {
    await asked;
    await route.continue();
  });
  const accounts = `/${company.slug}/comptes`;
  await page.route(accounts, async (route) => {
    const guards = page.waitForResponse(/\/api\/guards/);
    ask();
    await guards;
    await new Promise((later) => setTimeout(later, 1000));
    await route.continue();
  });
  await press(grid(page), "Créer le widget");
  await expect(its(page).getByRole("link", { name: "Effectif", exact: true })).toBeVisible(SLOW);
  await page.goto(accounts);
  await expect(page.getByRole("heading", { name: "Comptes", exact: true })).toBeVisible(SLOW);
});

test("les étapes d'un widget créé sont quittées avant que la liste le montre", async ({ company, page }) => {
  const claire = await company.admin();
  await claire.open(page, "objets/widgets/nouveau");
  await pick(page, "Chiffre");
  const place = () => page.evaluate(() => (history.state as { idx: number }).idx);
  const first = await place();
  await press(grid(page), "Continuer");
  await pick(page, "Contact");
  await press(grid(page), "Continuer");
  await line(page, "Nom").fill("Effectif");
  await line(page, "Nom en anglais").fill("Headcount");
  await line(page, "Valeur").selectOption("Nombre de fiches");
  expect(await place()).toBe(first + 2);
  // Meanwhile the editor is still there: from now on, going back over its steps
  // would cancel an address that someone opens.
  let answer = () => {};
  const answered = new Promise<void>((resolve) => (answer = resolve));
  await page.route(/\/api\/guards/, async (route) => {
    await answered;
    await route.continue();
  });
  await press(grid(page), "Créer le widget");
  await expect(its(page).getByRole("link", { name: "Effectif", exact: true })).toBeVisible(SLOW);
  expect(await place()).toBe(first);
  await expect(line(page, "Nom")).toHaveValue("Effectif");
  answer();
  await expect(page).toHaveURL(/\/objets\/widgets\/[0-9a-f-]{36}$/, SLOW);
  expect(await place()).toBe(first);
});

test("un widget se règle, et le journal le raconte", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  const port = await claire.account("Brasserie du Port");
  await people(claire, port.id, [["Lina", "Roche", "Cuisine"]]);
  await openWidget(claire, page, "Équipe");
  // The button itself tells whether something is left to save.
  const saved = page.getByRole("button", { name: "Enregistré", exact: true });
  await expect(saved).toBeDisabled();
  await line(page, "Au plus").fill("1");
  await expect(saved).toHaveCount(0);
  await expect(preview(page).getByRole("listitem")).toHaveCount(1);
  await page.getByLabel("Aperçu avec").selectOption("Brasserie du Port");
  await expect(preview(page).getByRole("listitem")).toHaveText([/Lina Roche/]);

  // Leaving asks first.
  await its(page).getByRole("link", { name: "Nouveau widget" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await press(page, "Enregistrer");
  await expect(grid(page).getByText("Modifications enregistrées.")).toBeVisible();
  await expect(saved).toBeDisabled();
  await expect(saved).toBeFocused();
  // Nothing is left to save.
  await claire.open(page, "reglages/evenements");
  const event = page.getByRole("listitem").filter({ hasText: "Équipe" }).first();
  await event.getByRole("button").first().click();
  const change = event.getByRole("row").nth(1);
  await expect(change.getByRole("cell").first()).not.toContainText("Au plus");
  await expect(change.getByRole("cell").last()).toContainText("Au plus : 1");
});

test("un widget change de forme, puis d'objet s'il n'est placé nulle part", async ({
  company,
  page,
}) => {
  const { claire } = await simple(company, page);
  await openWidget(claire, page, "Équipe");
  await line(page, "Forme").selectOption("Chiffre");
  await expect(preview(page)).toContainText("Il reste des réglages à faire.");
  // Several records: only what is counted, and never a text.
  await expect(line(page, "Valeur").getByRole("option", { name: "Nombre de fiches" })).toHaveCount(1);
  await expect(line(page, "Valeur").getByRole("option", { name: "Nom complet" })).toHaveCount(0);
  await line(page, "Valeur").selectOption("Nombre de fiches");
  await expect(preview(page)).toContainText("2");
  await expect(grid(page).getByText("il garde son objet")).toBeVisible();
  await expect(grid(page).getByRole("combobox", { name: "Objet", exact: true })).toHaveCount(0);

  await widget(claire, "Total", "number", "contact", { places: { value: count } });
  await openWidgetAfterLeaving(claire, page, "Total");
  await line(page, "Objet").selectOption("Compte");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Changer d'objet ?");
  await press(dialog, "Annuler");
  await expect(line(page, "Objet").locator("option:checked")).toHaveText("Contact");
  await line(page, "Objet").selectOption("Compte");
  await press(dialog, "Changer d'objet");
  await expect(line(page, "Valeur")).toHaveValue("");
});

async function openWidgetAfterLeaving(claire: Person, page: Page, name: string) {
  page.once("dialog", (dialog) => void dialog.accept());
  await openWidget(claire, page, name);
}

test("depuis la fiche, le widget se crée dans « Modules » puis se place où j'étais", async ({
  company,
  page,
}) => {
  await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await line(page, "Nom").fill("Les gens");
  await addIn(page, "Nouveau widget", "Les gens");

  await expect(page.getByText("ce widget sera ajouté dans « Les gens »")).toBeVisible(SLOW);
  await pick(page, "Barres");
  await press(grid(page), "Continuer");
  // There is only one module to keep it in.
  await expect(page.getByRole("radio", { name: "Module de base", exact: true })).toBeChecked();
  await pick(page, "Contact");
  await press(grid(page), "Continuer");
  await line(page, "Nom").fill("Contacts par fonction");
  await line(page, "Nom en anglais").fill("Contacts by job title");
  await line(page, "Groupe").selectOption("Fonction");
  await line(page, "Valeur").selectOption("Nombre de fiches");
  await press(grid(page), "Créer et revenir à la fiche");

  await expect(
    page.getByText("« Contacts par fonction » est ajouté dans « Les gens »."),
  ).toBeVisible(SLOW);
  await expect(subject(page)).toHaveText("Contacts par fonction");
  await expect(card(page, "Contacts par fonction")).toContainText("Comptable");
  const frame = page.locator(".arrange-frame", { hasText: "Les gens" });
  await expect(frame.locator(".widget h2")).toHaveText(["Équipe", "Contacts par fonction"]);

  // Given up: nothing of what was changed is lost.
  await set(page, "Les gens");
  await addIn(page, "Nouveau widget", "Les gens");
  await expect(page.getByText("ce widget sera ajouté dans « Les gens »")).toBeVisible(SLOW);
  await grid(page).getByRole("link", { name: "Annuler" }).click();
  await expect(frame.locator(".widget h2")).toHaveText(["Équipe", "Contacts par fonction"], SLOW);
  await saved(page);
  await expect(card(page, "Contacts par fonction")).toContainText("Gérante");
});

test("un widget placé mène à ses réglages, puis revient à la fiche", async ({ company, page }) => {
  await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await line(page, "Nom").fill("Les gens");
  await set(page, "Équipe");
  await act(page, "Changer ce qu'il montre, dans « Modules »");
  // The same settings are also where it is placed.
  await expect(page.getByRole("button", { name: "Enregistrer et revenir à la fiche" })).toBeVisible(SLOW);
  await line(page, "Sous-titre").selectOption("Fonction", SLOW);
  await press(page, "Enregistrer et revenir à la fiche");
  await expect(card(page, "Équipe")).toContainText("Comptable", SLOW);
  await expect(subject(page)).toHaveText("Équipe");
  await expect(
    page.locator(".arrange").getByRole("button", { name: "Régler « Les gens »" }),
  ).toBeVisible();

  await act(page, "Changer ce qu'il montre, dans « Modules »");
  // The same settings are also where it is placed.
  await expect(page.getByRole("button", { name: "Enregistrer et revenir à la fiche" })).toBeVisible(SLOW);
  await line(page, "Sous-titre").selectOption("Rien", SLOW);
  await grid(page).getByRole("link", { name: "Annuler" }).click();
  await press(page.getByRole("dialog"), "Quitter sans enregistrer");
  await expect(card(page, "Équipe")).toContainText("Comptable", SLOW);
  await saved(page);
});

test("un guard se crée en chemin, et le widget suit", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await openWidget(claire, page, "Équipe");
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

  await expect(subject(page)).toHaveText("Équipe", SLOW);
  await expect(only.getByRole("combobox")).toHaveValue("prenom_nora");
  await expect(only).toContainText("1 sur 2.");
  await expect(line(page, "Sous-titre").locator("option:checked")).toHaveText("Fonction");
  await expect(preview(page).getByRole("listitem")).toHaveText([/Nora Petit.*Gérante/]);
  await press(page, "Enregistrer");
  await expect(grid(page).getByText("Modifications enregistrées.")).toBeVisible();
  const [guard] = await claire.api<{ used_by: { object: string }[] }[]>("GET", "/guards");
  expect(guard?.used_by).toMatchObject([{ object: "widget" }]);
});

test("les étapes d'un widget se règlent", async ({ company, page }) => {
  const claire = await company.admin();
  await arrange(claire);
  await brewery(claire);
  await openWidget(claire, page, "Ouverture du compte");
  await press(grid(page), "Ajouter une étape");
  await line(page, "Étape 6").fill("Adresse du site");
  await line(page, "Faite si").last().selectOption("Premier devis");
  await expect(preview(page)).toContainText("Adresse du site");
  await press(page, "Enregistrer");
  await expect(grid(page).getByText("Modifications enregistrées.")).toBeVisible();
});

test("un widget placé ne se supprime pas, et dit où il est", async ({ company, page }) => {
  const { claire, quai } = await simple(company, page);
  await openWidget(claire, page, "Équipe");
  const place = grid(page).getByRole("link", { name: "Fiche d'un compte" });
  await expect(place).toBeVisible();
  await press(grid(page), "Supprimer");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Fiche d'un compte");
  await expect(dialog).toContainText("Retirez-le d'abord de ces fiches.");
  await dialog.getByRole("link", { name: "Fiche d'un compte" }).click();
  await expect(page.locator(".arrange-bar")).toBeVisible(SLOW);
  await set(page, "Équipe");
  await act(page, "Supprimer");
  await press(page, "Enregistrer");
  // Without a record to go back to, the page stays.
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  await openWidget(claire, page, "Équipe");
  await press(grid(page), "Supprimer");
  await press(dialog, "Supprimer le widget");
  await opened(page, "Widgets");
  await expect(its(page)).toContainText("Un widget montre des données sur une fiche ou une page.", SLOW);
  expect(await claire.api<Json[]>("GET", "/widgets")).toHaveLength(0);
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
});

test("changer un widget placé sur plusieurs fiches demande confirmation", async ({
  company,
  page,
}) => {
  const { claire } = await simple(company, page);
  const colleagues = [section("main", "full", [placed("equipe", ["accounts", "contacts"])])];
  await claire.api("PUT", "/widgets/screens/contact/layout", layoutOf(colleagues));
  await openWidget(claire, page, "Équipe");
  await line(page, "Nom").fill("Les gens");
  await press(page, "Enregistrer");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Changer « Les gens » partout ?");
  await expect(dialog.getByRole("listitem")).toHaveText(["Fiche d'un compte", "Fiche d'un contact"]);
  await press(dialog, "Annuler");
  await expect(line(page, "Nom")).toHaveValue("Les gens");
  await press(page, "Enregistrer");
  await press(dialog, "Changer les deux fiches");
  await expect(grid(page).getByText("Modifications enregistrées.")).toBeVisible();
  await expect(its(page).getByRole("link", { name: "Les gens" })).toBeVisible();
});

test("deux administrateurs ne s'écrasent pas sur un widget", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  const rights = ["accounts.read", "contacts.read", "schemas.write"];
  const paul = await company.member(claire, "Paul Renaud", rights);
  await openWidget(claire, page, "Équipe");
  const [known] = await claire.api<{ id: string }[]>("GET", "/widgets");
  const theirs = {
    labels: { fr: "De Paul" },
    component: "list",
    object: "contact",
    definition: { places: { title: information("record.name") } },
  };
  await paul.api("PUT", `/widgets/${known!.id}`, theirs);
  await line(page, "Nom").fill("À moi");
  await press(page, "Enregistrer");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Paul Renaud vient de changer ce widget");
  await press(dialog, "Rester ici");
  await expect(line(page, "Nom")).toHaveValue("À moi");
  await press(page, "Enregistrer");
  await press(dialog, "Voir sa version");
  await expect(line(page, "Nom")).toHaveValue("De Paul", SLOW);
});

test("sans le droit, ou réglages verrouillés, tout se lit et rien ne se change", async ({
  company,
  page,
  browser,
  baseURL,
}) => {
  const { claire } = await simple(company, page);
  const other = await (await browser.newContext(baseURL ? { baseURL } : {})).newPage();
  const lea = await company.member(claire, "Léa Simon", [
    "accounts.read",
    "contacts.read",
  ]);
  await openWidget(lea, other, "Équipe");
  await expect(other.getByText("Lecture seule").first()).toBeVisible();
  await expect(its(other).getByRole("link", { name: "Nouveau widget" })).toHaveCount(0);
  await expect(grid(other).locator(".pg-line", { hasText: "Titre" }).first()).toContainText("Nom complet");
  await expect(grid(other).locator("select, input:enabled, .button")).toHaveCount(0);
  await lea.open(other, "objets/widgets/nouveau");
  await expect(other).toHaveURL(/\/objets(\/account|\/compte|$)/, SLOW);
  const input = { labels: { fr: "Autre" }, component: "list", object: "contact", definition: {} };
  await expect(lea.api("POST", "/widgets", input)).rejects.toThrow(/schemas\.write/);

  company.sql("UPDATE kernel.settings_lock SET locked = true");
  await openWidget(claire, page, "Équipe");
  await expect(grid(page).getByRole("link", { name: "Voir les environnements" })).toBeVisible();
  await expect(its(page).getByRole("link", { name: "Nouveau widget" })).toHaveCount(0);
  await expect(grid(page).locator(".pg-line", { hasText: "Forme" })).toContainText("Liste");
  await expect(grid(page).locator("select, input:enabled, .button")).toHaveCount(0);
  // It can still be seen with a record.
  await expect(preview(page).getByRole("listitem")).toHaveCount(2);
});

test("un widget se construit au clavier, sur un téléphone", async ({ company, page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await people(claire, quai.id, [["Hugo", "Denis", "Comptable"]]);
  await claire.open(page, "objets/widgets/nouveau");
  await expect(subject(page)).toBeVisible(SLOW);
  const press = page.keyboard;
  await page.getByRole("radio").first().focus();
  await press.press("Space");
  while (!(await page.getByRole("radio", { name: "Chiffre", exact: true }).isChecked())) {
    await press.press("ArrowDown");
  }
  await press.press("Enter");
  await expect(subject(page)).toHaveText("Nouveau widget");
  await expect(page.getByRole("radio", { name: "Contact", exact: true })).toBeVisible();
  // Only one module can have it: it is chosen already.
  const objects = page.getByRole("radiogroup", { name: "Objet", exact: true });
  await objects.getByRole("radio").first().focus();
  await press.press("Space");
  while (!(await page.getByRole("radio", { name: "Contact", exact: true }).isChecked())) {
    await press.press("ArrowDown");
  }
  await press.press("Enter");
  await line(page, "Nom").focus();
  await press.press("ControlOrMeta+a");
  await press.type("Personnes");
  await press.press("Tab");
  await press.type("People");
  await line(page, "Valeur").selectOption("Nombre de fiches");
  await line(page, "Nom").focus();
  await press.press("Enter");
  await expect(grid(page).getByText("Le widget est créé.")).toBeVisible(SLOW);
  await expect(subject(page)).toBeFocused();
  // Nothing sticks out.
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(wide).toBe(0);
});
