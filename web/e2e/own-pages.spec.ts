import type { Page } from "@playwright/test";
import { expect, nameIt, test, adding, addIn } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { opened } from "./families.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3123";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("own_pages", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const menu = (page: Page) => page.getByRole("navigation", { name: "Menu principal" });
const its = (page: Page) => page.getByRole("navigation", { name: "Pages", exact: true });
const entries = (page: Page) => menu(page).locator(".menu a");
const EMPTY = "Cette page est vide.";

test("a page is made in a module, composed, then seen by the roles that are ticked", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, production, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/accounts", { name: "Brasserie du Quai", status: "customer" });
  await inCopy("POST", "/environments/batch");
  const sales = { labels: { fr: "Ventes" }, descriptions: {} };
  await inCopy("POST", "/schemas/modules", { key: "sales", needs: [], ...sales });
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "deal",
    labels: { fr: "Opportunité" },
    plurals: { fr: "Opportunités" },
  });
  const count = { places: { value: [{ type: "calculation", calculation: "count" }] } };
  for (const [name, object] of [
    ["Affaires en cours", "m_sales:deal"],
    ["Nombre de comptes", "account"],
  ]) {
    await inCopy("POST", "/widgets", {
      labels: { fr: name },
      component: "number",
      object,
      definition: count,
    });
  }
  // It needs a record.
  await inCopy("POST", "/widgets", {
    labels: { fr: "Étapes du compte" },
    component: "rail",
    object: "account",
    definition: { steps: { type: "choice", information: "status" } },
  });
  const lea = await member(all, "Léa", ["accounts.read"]);
  const ines = await member(all, "Inès", ["contacts.read"]);
  const recette = `${HOME}/${copy.slug}`;

  // Its name and its key.
  const page = await pageOf(browser, all.token);
  await page.goto(`${recette}/objets/nos-modules/sales`);
  await expect(its(page).getByRole("link", { name: "Fiche « Opportunité »" })).toBeVisible(SLOW);
  await its(page).getByRole("link", { name: "Nouvelle page", exact: true }).click();
  await shows(page, "Nouvelle page");
  await expect(gridOf(page).getByText("Au départ, seul l'administrateur la voit.")).toBeVisible();
  await nameIt(page, "Suivi commercial", "Sales follow-up");
  await expect(gridOf(page).getByText("sales_follow_up", { exact: true })).toBeVisible();
  await button(page, "Créer la page").click();
  await shows(page, "Suivi commercial");
  await expect(page.getByText("La page est créée.")).toBeVisible();
  await expect(page.getByText(EMPTY)).toBeVisible();
  // Not in the menu unless someone asks for it.
  await expect(typed(page, "Y figurer")).toHaveValue("false");
  await expect(menu(page).getByRole("link", { name: "Suivi commercial" })).toHaveCount(0);

  // Only the widgets in reach, and none that needs a record. The list of the records is there too.
  await page.locator(".arrange-add").click();
  const offered = (await adding(page)).getByRole("menuitem");
  await expect(offered).toHaveText([
    "Section",
    /^La liste «\s/,
    /^Affaires en cours/,
    "Nouveau widget",
    "Ne vont pas sur cette page (2)",
  ]);
  await offered.last().click();
  // The others are told apart, with what keeps them away.
  const refused = gridOf(page).getByRole("list", { name: "Ne vont pas sur cette page" });
  await expect(refused.getByRole("listitem")).toHaveCount(2);
  await expect(refused.getByRole("listitem").filter({ hasText: "Nombre de comptes" })).toContainText(
    "cochez ce module dans « A besoin de », dans « Ventes »",
  );
  await button(page, "Fermer").click();
  await addIn(page, /^Affaires en cours/);
  // Leaving can save it, and goes on.
  await menu(page).getByRole("link", { name: "Contacts" }).click();
  await page.getByRole("button", { name: "Enregistrer et quitter" }).click();
  await expect(page).toHaveURL(/\/contacts$/, SLOW);
  const module = `${recette}/objets/nos-modules/sales`;
  await page.goto(module);
  await gridOf(page).getByRole("checkbox", { name: /^Module de base/ }).check(SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await its(page).getByRole("link", { name: "Suivi commercial" }).click();
  await shows(page, "Suivi commercial");
  await page.getByRole("button", { name: "Régler « Section sans nom »" }).click();
  await adding(page);
  await expect(offered).toHaveCount(6);
  await expect(offered.filter({ hasText: "Étapes" })).toHaveCount(0);
  await offered.last().click();
  await expect(refused.getByRole("listitem")).toHaveCount(1);
  await expect(refused).toContainText("Étapes du compte");
  await expect(refused).toContainText("Il montre une seule fiche, et cette page les montre toutes.");

  // One that is not there yet is built on the way: nothing is lost.
  await addIn(page, "Nouveau widget");
  await page.getByRole("radio", { name: "Chiffre", exact: true }).check(SLOW);
  await button(page, "Continuer").click();
  // It is kept in the module of its object: two are possible here, the one of the page first.
  const inModule = gridOf(page).getByRole("radio", { name: "Ventes", exact: true });
  await expect(inModule).toBeChecked();
  await gridOf(page).getByRole("radio", { name: "Module de base", exact: true }).check();
  await gridOf(page).getByRole("radio", { name: "Compte", exact: true }).check();
  await button(page, "Continuer").click();
  await nameIt(page, "Clients", "Customers");
  await typed(page, "Valeur").selectOption("Nombre de fiches");
  await button(page, "Créer et revenir à la page").click();
  await expect(page.getByText("« Clients » est ajouté dans « Section sans nom ».")).toBeVisible(
    SLOW,
  );
  const widget = (name: string) => page.locator(".widget", { hasText: name });
  await expect(widget("Clients")).toContainText("1", SLOW);

  // Its place in the menu, and who sees it.
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await shows(page, "Suivi commercial");
  await typed(page, "Y figurer").selectOption("Oui");
  await typed(page, "Placée après").selectOption("Contacts");
  const administrator = gridOf(page).getByRole("checkbox", { name: "Administrateur" });
  await expect(administrator).toBeChecked();
  await expect(administrator).toBeDisabled();
  await gridOf(page).getByRole("checkbox", { name: "Rôle de Léa" }).check();
  await gridOf(page).getByRole("checkbox", { name: "Rôle de Inès" }).check();
  await expect(gridOf(page).getByText("Chacun n'y voit que les fiches")).toBeVisible();
  // Nothing is lost by going elsewhere by mistake.
  await its(page).getByRole("link", { name: "Nouvelle page", exact: true }).click();
  await expect(page.getByText("Vos changements sur la page seront perdus.")).toBeVisible();
  await page.getByRole("button", { name: "Continuer à personnaliser" }).click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect(entries(page)).toHaveText([
    "Comptes",
    "Contacts",
    "Suivi commercial",
    "Rapports",
    "Imports",
    "Modules",
    "Réglages",
  ]);

  // Each one only sees what they have a right to.
  const seller = await pageOf(browser, lea);
  await seller.goto(recette);
  await menu(seller).getByRole("link", { name: "Suivi commercial" }).click(SLOW);
  await expect(seller.getByRole("heading", { name: "Suivi commercial", exact: true })).toBeVisible();
  await expect(seller.locator(".widget", { hasText: "Clients" })).toContainText("1", SLOW);
  await expect(seller.getByText("Affaires en cours")).toHaveCount(0);
  await expect(seller.getByRole("link", { name: "Composer la page" })).toHaveCount(0);
  const reader = await pageOf(browser, ines);
  await reader.goto(`${recette}/pages/sales/sales_follow_up`);
  await expect(
    reader.getByText("Vous n'avez accès à aucune des données de cette page."),
  ).toBeVisible(SLOW);

  // The screen of the roles tells the same, and takes it back.
  await page.goto(`${recette}/reglages/roles`);
  await page.getByRole("link", { name: "Rôle de Inès", exact: true }).click(SLOW);
  await page.getByRole("checkbox", { name: "Suivi commercial : voir", exact: true }).uncheck();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByRole("link", { name: "Créer un rôle" })).toBeVisible();
  await expect(page.getByText("Suivi commercial : voir.")).toHaveCount(1);
  await reader.reload();
  await expect(reader.getByText("Vous n'avez accès")).toHaveCount(0);
  await expect(menu(reader).getByRole("link", { name: "Contacts", exact: true })).toBeVisible(SLOW);
  await expect(menu(reader).getByRole("link", { name: "Suivi commercial" })).toHaveCount(0);
  await reader.close();
  await seller.close();

  // Someone else changed it meanwhile.
  await page.goto(`${module}/pages/sales_follow_up`);
  await shows(page, "Suivi commercial");
  await typed(page, "Nom").fill("Mon suivi");
  const other = await pageOf(browser, all.token);
  await other.goto(`${module}/pages/sales_follow_up`);
  await shows(other, "Suivi commercial");
  await typed(other, "Nom").fill("Suivi des ventes");
  await other.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(other.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await other.close();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Voir sa version" }).click();
  await shows(page, "Suivi des ventes");

  // By keyboard, on a phone: another page, out of the menu.
  const phone = await pageOf(browser, all.token);
  await phone.setViewportSize({ width: 390, height: 844 });
  const fits = () =>
    expect
      .poll(() => phone.evaluate(() => document.documentElement.scrollWidth - innerWidth))
      .toBeLessThanOrEqual(0);
  await phone.goto(`${module}/nouvelle-page`);
  await shows(phone, "Nouvelle page");
  // The page comes first. What can be opened is above once asked, and as wide as the screen.
  await expect(typed(phone, "Nom")).toBeInViewport();
  const reveal = phone.getByRole("button", { name: /^Modules ·/ });
  await expect(phone.locator(".objects-choices")).toBeHidden();
  await reveal.click();
  await expect(phone.locator(".objects-choices")).toBeVisible();
  expect(
    await phone.locator(".objects-choices").evaluate((one) => one.scrollWidth - one.clientWidth),
  ).toBeLessThanOrEqual(0);
  await reveal.click();
  await expect(phone.locator(".objects-choices")).toBeHidden();
  await typed(phone, "Nom").focus();
  await phone.keyboard.type("Bilan");
  await phone.keyboard.press("Tab");
  await expect(typed(phone, "Nom en anglais")).toBeFocused();
  await phone.keyboard.type("Sales follow-up");
  await phone.keyboard.press("Enter");
  await expect(
    gridOf(phone).getByText("La clé « sales_follow_up » est déjà celle de la page"),
  ).toBeVisible();
  await typed(phone, "Nom en anglais").fill("Review");
  // It can go in the menu as soon as it is made.
  await typed(phone, "Y figurer").selectOption("Oui");
  await typed(phone, "Nom en anglais").focus();
  await fits();
  await phone.keyboard.press("Enter");
  await shows(phone, "Bilan");
  await phone.locator(".arrange-add").focus();
  await phone.keyboard.press("Enter");
  await phone.locator(".arrange").getByRole("button", { name: "Ajouter dans « Section sans nom »" }).focus();
  await phone.keyboard.press("Enter");
  await phone.getByRole("menuitem", { name: /^Affaires/ }).focus();
  await phone.keyboard.press("Enter");
  await phone.locator(".arrange").getByRole("button", { name: "Déplacer « Affaires en cours »" }).focus();
  await phone.keyboard.press("ArrowDown");
  await phone.getByRole("button", { name: "Enregistrer", exact: true }).focus();
  await phone.keyboard.press("Enter");
  await expect(phone.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await typed(phone, "Y figurer").selectOption("Non");
  await expect(typed(phone, "Placée après")).toHaveCount(0);
  await phone.getByRole("button", { name: "Enregistrer", exact: true }).focus();
  await phone.keyboard.press("Enter");
  await expect(phone.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await fits();
  await phone.goto(`${recette}/pages/sales/review`);
  await expect(phone.locator(".widget", { hasText: "Affaires en cours" })).toContainText("0", SLOW);
  await fits();
  await phone.close();
  await page.reload();
  await expect(its(page).getByRole("link", { name: "Bilan" })).toBeVisible(SLOW);
  await expect(menu(page).getByRole("link", { name: "Bilan" })).toHaveCount(0);

  // Deleted: its widgets stay.
  await its(page).getByRole("link", { name: "Bilan" }).click();
  await shows(page, "Bilan");
  await button(page, "Supprimer la page").click();
  const dialog = page.getByRole("dialog", { name: "Supprimer « Bilan » ?" });
  await expect(dialog).toContainText("Le rôle Administrateur ne la verra plus.");
  await expect(dialog).toContainText("Ses widgets restent dans le module.");
  await dialog.getByRole("button", { name: "Supprimer la page", exact: true }).click();
  await expect(gridOf(page).getByText("La page « Bilan » est supprimée.")).toBeVisible(SLOW);
  await expect(its(page).getByRole("link", { name: "Bilan" })).toHaveCount(0);
  await expect(
    (await opened(page, "Widgets")).getByRole("link", { name: "Affaires en cours" }),
  ).toBeVisible();
  await page.close();

  // In production with its module, where it can only be read.
  await inCopy("POST", "/environments/batch/close", { name: "Suivi" });
  const wide = await pageOf(browser, all.token);
  await wide.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(wide.getByText("Page : Suivi des ventes").first()).toBeVisible(SLOW);
  await wide.getByRole("button", { name: "Mettre en production", exact: true }).click();
  await expect(wide.getByRole("button", { name: "Mettre en production", exact: true })).toHaveCount(
    0,
    { timeout: 60_000 },
  );
  await wide.goto(`${HOME}/${production.slug}/objets/nos-modules/sales/pages/sales_follow_up`);
  await shows(wide, "Suivi des ventes");
  await expect(
    gridOf(wide).getByText("s'applique en production avec son module."),
  ).toBeVisible();
  await expect(gridOf(wide).getByRole("link", { name: "Voir les environnements" })).toBeVisible();
  await expect(gridOf(wide).getByRole("checkbox", { name: "Rôle de Léa" })).toBeChecked();
  await expect(gridOf(wide).getByRole("checkbox", { name: "Rôle de Léa" })).toBeDisabled();
  await expect(wide.locator(".widget", { hasText: "Clients" })).toContainText("0", SLOW);
  await expect(wide.locator(".arrange-bar")).toHaveCount(0);
  await wide.close();
});
