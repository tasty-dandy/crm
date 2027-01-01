import { addProperty, expect, nameIt, test, act, addIn, adding } from "./company.ts";
import {
  arrange,
  brewery,
  card,
  count,
  customize,
  filled,
  grid,
  grip,
  guard,
  information,
  JOB_TITLE,
  type Json,
  lay,
  line,
  loaded,
  people,
  placed,
  press,
  relation,
  save,
  saved,
  section,
  set,
  simple,
  SLOW,
  subject,
  tabs,
  widget,
} from "./screens.ts";

test("un administrateur compose la fiche depuis la page de départ", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await people(claire, quai.id, [
    ["Hugo", "Denis", "Comptable"],
    ["Nora", "Petit", "Gérante"],
  ]);
  const definition = { places: { title: information("record.name"), subtitle: information(JOB_TITLE) } };
  await widget(claire, "Équipe du compte", "list", "contact", definition);
  await widget(claire, "Personnes", "number", "contact", { places: { value: count } });
  await claire.open(page, `comptes/${quai.id}`);
  await customize(page);
  await expect(page.getByText("Toute l'entreprise la verra ainsi.")).toBeVisible();
  await expect(page.getByLabel("Voir avec")).toHaveValue(quai.id);

  await press(page, "Ajouter une section");
  await expect(subject(page)).toHaveText("Section sans nom");
  await line(page, "Nom").fill("Principale");
  await line(page, "Largeur").selectOption("Deux tiers");
  await expect(page.getByText("Section vide : elle ne se voit pas sur la fiche.")).toBeVisible();

  // Those that exist, by module.
  const offered = await adding(page, "Principale");
  await expect(offered).toContainText("Dans « Principale »");
  await expect(offered).toContainText("Module de base");
  await expect(offered.getByRole("menuitem")).toHaveText([
    "Section",
    "Équipe du compte Liste",
    "Personnes Chiffre",
    "Nouveau widget",
  ]);
  // Each one tells what it is at a glance.
  await expect(offered.getByRole("menuitem").locator(".icon")).toHaveCount(4);
  await offered.getByRole("menuitem", { name: "Équipe du compte Liste" }).click();
  await expect(subject(page)).toHaveText("Équipe du compte");
  await expect(subject(page)).toBeFocused();
  await expect(grid(page).getByRole("button", { name: "Compte › Contacts" })).toBeVisible();
  const team = card(page, "Équipe du compte");
  await expect(team.getByRole("listitem")).toHaveText([/Hugo Denis.*Comptable/, /Nora Petit.*Gérante/]);

  // Nobody else sees anything before it is saved.
  const layout = () => claire.api<{ sections: Json[] }>("GET", "/widgets/screens/account/layout");
  expect(JSON.stringify(await layout())).not.toContain("Principale");
  await saved(page);
  await expect(page).toHaveURL(new RegExp(`/comptes/${quai.id}$`));
  await expect(team).toContainText("Nora Petit");
  await expect(page.getByRole("region", { name: "Principale" })).toContainText("Équipe du compte");
  // Its place stays below for what the modules supply.
  await expect(page.getByRole("heading", { name: "Adresses", exact: true })).toBeVisible();

  // The journal tells what changed, before and after.
  await customize(page);
  await set(page, "Principale");
  await line(page, "Largeur").selectOption("Moitié");
  await saved(page);
  await claire.open(page, "reglages/evenements");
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
  await press(page.locator(".arrange-frame"), "Ajouter une section");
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
  await act(page, "Avant");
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

test("retirer une section ne supprime pas ses widgets", async ({ company, page }) => {
  await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await act(page, "Supprimer");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Équipe quitte cette fiche.");
  await press(dialog, "Annuler");
  await expect(card(page, "Équipe")).toBeVisible();
  await act(page, "Supprimer");
  await press(dialog, "Supprimer la section");
  await expect(card(page, "Équipe")).toHaveCount(0);
  await saved(page);

  await customize(page);
  await press(page, "Ajouter une section");
  // Without anything, nothing is asked.
  await act(page, "Supprimer");
  await expect(dialog).toHaveCount(0);
  await press(page, "Ajouter une section");
  await addIn(page, "Équipe Liste");
  await expect(card(page, "Équipe")).toContainText("Hugo Denis");
});

test("tout se déplace au clavier et à la souris", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  const note = { places: { information: information("name") } };
  await widget(claire, "Fiche", "details", "account", note);
  await lay(claire, [
    {
      ...section("main", "full", [placed("equipe", ["contacts"]), placed("fiche")]),
      labels: { fr: "Principale" },
    },
    { ...section("next", "full", []), labels: { fr: "Suite" } },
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
  await set(page, "Équipe");
  await press(grid(page), "Compte › Contacts");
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
  await expect(grid(page).getByText("Contacts : 2, pour Brasserie du Quai")).toBeVisible();

  // It goes to contacts, whatever the way: here those of the companies of the group.
  await relation(page, /^Comptes rattachés/).focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.locator('[role="treeitem"][aria-level="3"]', { hasText: /^Contacts/ }).click();
  await press(grid(page), "Continuer");
  await expect(
    grid(page).getByRole("button", { name: "Compte › Comptes rattachés · Compte › Contacts" }),
  ).toBeVisible();
  await expect(card(page, "Équipe").getByRole("listitem")).toHaveCount(0);
});

test("un guard se crée en chemin sans rien perdre", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await customize(page);
  await set(page, "Principale");
  await line(page, "Nom").fill("Les gens");
  await set(page, "Équipe");
  const when = grid(page).locator(".pg-line", { hasText: "Si la fiche" });
  await press(when, "Nouveau guard");

  await expect(page.getByText("vous reviendrez à « Équipe »")).toBeVisible(SLOW);
  await page.reload();
  await nameIt(page, "Au bord de l'eau");
  await press(page, "Condition sur : compte");
  await page.getByLabel("Information", { exact: true }).selectOption("Nom");
  await page.getByLabel("Valeur", { exact: true }).fill("Brasserie du Quai");
  await press(page, "Créer et revenir");

  // All is as it was, with the guard.
  await expect(subject(page)).toHaveText("Équipe", SLOW);
  const chosen = when.getByRole("combobox").locator("option:checked");
  await expect(chosen).toHaveText("Au bord de l'eau");
  await expect(page.locator(".arrange").getByRole("button", { name: "Régler « Les gens »" })).toBeVisible();

  // Given up: the previous one is still chosen.
  await press(when, "Nouveau guard");
  await expect(page.getByText("vous reviendrez à « Équipe »")).toBeVisible(SLOW);
  await page.getByRole("link", { name: "Annuler" }).or(page.getByRole("button", { name: "Annuler" })).click();
  await expect(subject(page)).toHaveText("Équipe", SLOW);
  await expect(chosen).toHaveText("Au bord de l'eau");
  await press(when, "Voir le guard");
  await expect(page.getByText("Vous réglez « Équipe ».")).toBeVisible(SLOW);
  await page.goBack();
  await expect(chosen).toHaveText("Au bord de l'eau", SLOW);
  await saved(page);
  await expect(card(page, "Équipe").getByRole("listitem")).toHaveCount(2);
  const [guard] = await claire.api<{ used_by: { object: string }[] }[]>("GET", "/guards");
  expect(guard?.used_by).toMatchObject([{ object: "screen_layout" }]);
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
    { ...section("main", "full", [placed("equipe", ["contacts"])]), labels: { fr: "De Paul" } },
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
  const offered = await adding(page);
  await expect(offered.getByRole("menuitem", { name: "Équipe Liste" })).toBeVisible();
});

test("chaque étape ouvre un onglet de la fiche", async ({ company, page }) => {
  const claire = await company.admin();
  await arrange(claire);
  const quai = await brewery(claire);
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  await customize(page);
  await set(page, "Ouverture du compte");
  await expect(line(page, "Identité vérifiée").locator("option:checked")).toHaveText("Historique");
  await line(page, "Identité vérifiée").selectOption("Groupe");
  await line(page, "Contact principal").selectOption("Historique");
  await saved(page);
  const rail = page.getByRole("list", { name: "Ouverture du compte" });
  await rail.getByRole("button", { name: "Contact principal" }).click();
  await expect(tabs(page).getByRole("link", { name: "Historique" })).toBeFocused();
});

test("un bloc qui ne montre rien se choisit quand même d'un clic", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await claire.open(page, `comptes/${quai.id}`);
  await customize(page);
  // No workflow is about this record, and nothing is related to it: they are not on its page.
  const empty = page
    .getByText("Vide pour l'instant : ce bloc ne se voit pas sur cette fiche.")
    .filter({ visible: true });
  await expect(empty).toHaveCount(2, SLOW);
  await empty.first().scrollIntoViewIfNeeded();
  // Nothing inside answers to a click: the block around does.
  const box = (await empty.first().boundingBox())!;
  await page.mouse.click(box.x + 5, box.y + 5);
  await expect(subject(page)).toHaveText("Workflows");
});

test("le crayon d'un composant n'apparaît qu'au survol", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await claire.open(page, `comptes/${quai.id}`);
  await customize(page);
  const block = page.locator(".arrange-widget").filter({ hasText: "Adresses" }).first();
  const handle = block.locator("> .arrange-handle");
  await page.mouse.move(0, 0);
  await expect(handle).toHaveCSS("opacity", "0");
  await block.hover();
  await expect(handle).toHaveCSS("opacity", "1");
  // Chosen, it stays.
  await block.click();
  await page.mouse.move(0, 0);
  await expect(block).toHaveClass(/selected/);
  await expect(handle).toHaveCSS("opacity", "1");
});

test("un bloc du CRM a son titre, sa condition et ses champs", async ({ company, page }) => {
  const claire = await company.admin();
  for (const [key, name] of [
    ["origin", "Origine"],
    ["flavour", "Saveur"],
  ]) {
    await addProperty(claire, { key, labels: { fr: name }, type: "text", multiple: false });
  }
  await guard(claire, "Site connu", filled("website"));
  const quai = await claire.account("Brasserie du Quai", {
    status: "customer",
    extended: { origin: "Salon", flavour: "Houblon" },
  });
  await claire.open(page, `comptes/${quai.id}`);
  await customize(page);
  const block = page.locator(".arrange-widget").filter({ hasText: "Salon" });
  await block.getByRole("button", { name: /^Régler/ }).first().click();
  await expect(grid(page).getByText("Sans nom, il garde le sien.")).toBeVisible();
  await line(page, "Nom").fill("Profil");
  await expect(block.getByRole("heading", { name: "Profil", exact: true })).toBeVisible();
  await expect(subject(page)).toHaveText("Profil");

  await line(page, "Montrer").selectOption("Un choix");
  await press(grid(page), "Retirer Saveur");
  await expect(block).not.toContainText("Houblon");
  await expect(block).toContainText("Salon");

  // The next one is only for some of the records.
  await set(page, "Adresses");
  const when = grid(page).locator(".pg-line", { hasText: "Si la fiche" });
  await when.getByRole("combobox").selectOption("Site connu");
  await saved(page);
  await expect(page.getByRole("heading", { name: "Profil", exact: true })).toBeVisible();
  await expect(page.getByText("Salon")).toBeVisible();
  await expect(page.getByText("Houblon")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Adresses", exact: true })).toHaveCount(0);
});

test("un widget se change dans la grille, avec la page", async ({ company, page }) => {
  const { claire, quai } = await simple(company, page);
  await customize(page);
  await set(page, "Équipe");
  await line(page, "Sous-titre").selectOption("Fonction");
  await expect(card(page, "Équipe")).toContainText("Comptable");
  await line(page, "Nom").fill("Les gens");
  await expect(card(page, "Les gens")).toContainText("Comptable");
  await expect(grid(page).getByText("Enregistrez pour ouvrir ses réglages")).toBeVisible();

  // Nothing is saved yet, and all of it can be undone.
  const now = () => claire.api<{ labels: { fr: string } }[]>("GET", "/widgets");
  expect((await now())[0]!.labels.fr).toBe("Équipe");
  await set(page, "Les gens");
  await page.keyboard.press("Control+z");
  await expect(card(page, "Équipe")).toContainText("Comptable");

  // What is missing is told where it is set.
  await line(page, "Nom").fill("");
  await set(page, "Principale");
  await save(page);
  await expect(subject(page)).toHaveText("Liste");
  await expect(line(page, "Nom")).toHaveAttribute("aria-invalid", "true");
  await line(page, "Nom").fill("Les gens");
  await saved(page);
  await expect(card(page, "Les gens")).toContainText("Comptable");
  expect((await now())[0]!.labels.fr).toBe("Les gens");

  // On two pages, people know that both change.
  const path = "/widgets/screens/contact/layout";
  await claire.api("PUT", path, {
    version: null,
    sections: [section("top", "full", [placed("equipe", ["accounts", "contacts"])])],
  });
  await claire.open(page, `comptes/${quai.id}`);
  await customize(page);
  await set(page, "Les gens");
  await expect(grid(page).getByText(/Il sert aussi ailleurs/)).toBeVisible();
});

test("un guard créé depuis le contenu d'un widget va au widget", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await customize(page);
  await set(page, "Équipe");
  await line(page, "Nom").fill("Les gens");
  const only = grid(page).locator(".pg-line", { hasText: "Seulement si" });
  await press(only, "Nouveau guard");
  await expect(page.getByText("vous reviendrez à « Les gens »")).toBeVisible(SLOW);
  await nameIt(page, "Prénom Nora");
  await press(page, "Condition sur : contact");
  await page.getByLabel("Information", { exact: true }).selectOption("Prénom");
  await page.getByLabel("Valeur", { exact: true }).fill("Nora");
  await press(page, "Créer et revenir");
  await expect(subject(page)).toHaveText("Les gens", SLOW);
  await expect(only.getByRole("combobox").locator("option:checked")).toHaveText("Prénom Nora");
  await expect(card(page, "Les gens").getByRole("listitem")).toHaveText([/Nora Petit/]);
  await saved(page);
  await expect(card(page, "Les gens").getByRole("listitem")).toHaveCount(1);
  const [guard] = await claire.api<{ used_by: { object: string }[] }[]>("GET", "/guards");
  expect(guard?.used_by).toMatchObject([{ object: "widget" }]);
});

test("un composant se déplace à la souris et se supprime au bouton droit", async ({
  company,
  page,
}) => {
  await simple(company, page);
  await page.setViewportSize({ width: 1280, height: 2400 });
  await customize(page);
  const card = page.locator(".arrange-widget", { hasText: "Équipe" });
  const menu = page.getByRole("menu");
  const keep = menu.getByText("Il reste proposé dans le menu « + ».");

  // Taken by its content, not by its handle.
  await page.getByRole("button", { name: "Ajouter une section" }).first().click();
  const fresh = page.locator(".arrange-frame.selected");
  await card.dragTo(fresh.locator(".arrange-empty"), { sourcePosition: { x: 60, y: 90 } });
  await expect(fresh.locator(".arrange-widget")).toHaveCount(1);

  await card.click({ button: "right" });
  await expect(menu.getByRole("menuitem")).toHaveText(["Supprimer"]);
  await expect(keep).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await card.click({ button: "right" });
  await menu.getByRole("menuitem", { name: "Supprimer" }).click();
  await expect(card).toHaveCount(0);

  // A section, empty now: nothing more is asked.
  const count = await page.locator(".arrange-frame").count();
  await fresh.getByRole("button", { name: "Régler « Section sans nom »" }).click({ button: "right" });
  await expect(menu.getByRole("menuitem")).toHaveText(["Supprimer"]);
  await expect(keep).toHaveCount(0);
  await menu.getByRole("menuitem", { name: "Supprimer" }).click();
  await expect(page.locator(".arrange-frame")).toHaveCount(count - 1);
});
