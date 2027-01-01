import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3141";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("page_menu", ADDRESS, {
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
const bar = (page: Page, name: string) =>
  page.locator(".arrange-bar").getByRole("button", { name, exact: true });

test("the list of an object, a title of the menu, and a link from a page to another", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const sales = { labels: { fr: "Commerce" }, descriptions: {} };
  await inCopy("POST", "/schemas/modules", { key: "sales", needs: [], ...sales });
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "deal",
    labels: { fr: "Opportunité", en: "Deal" },
    plurals: { fr: "Opportunités", en: "Deals" },
  });
  const deals = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_sales.deal");
  await inCopy("POST", `/schemas/${deals.id}/fields`, {
    key: "stage",
    labels: { fr: "Étape", en: "Stage" },
    type: "text",
    multiple: false,
  });
  // Without any record, the list has no columns to show. A copy that changes takes none.
  await inCopy("POST", "/environments/batch/close", { name: "Objet" });
  await inCopy("POST", "/records/sales/deal", { name: "Atelier", assigned_user_id: null });
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/widgets/pages/sales", {
    key: "follow_up",
    labels: { fr: "Suivi" },
    in_menu: true,
  });
  const lea = await member(all, "Léa", ["m_sales:deal.read", "m_sales:page:follow_up.read"]);
  const recette = `${HOME}/${copy.slug}`;
  const module = `${recette}/objets/nos-modules/sales`;
  const page = await pageOf(browser, all.token);

  // A page only asks for its name. The list is placed on it, like a widget.
  await page.goto(`${module}/nouvelle-page`);
  await shows(page, "Nouvelle page");
  await expect(typed(page, "Ce qu'elle montre")).toHaveCount(0);
  await nameIt(page, "Opportunités", "Deals");
  await button(page, "Créer la page").click();
  await expect(page.getByText("La page est créée.")).toBeVisible(SLOW);
  await page.locator(".arrange-add").click();
  await button(page, "Widget").click();
  await gridOf(page).getByRole("button", { name: /^La liste « Opportunités »/ }).click();
  await shows(page, "La liste « Opportunités »");
  await expect(page.locator(".arrange-screen").getByText("Nouvelle fiche").first()).toBeVisible(SLOW);
  // What is told to those who use the page would only be in the way here.
  await expect(page.locator(".arrange-list .banner")).toHaveCount(0);
  await expect(page.locator(".arrange-list").getByText("Saisie en pause.")).toHaveCount(0);
  // It shows everything, until people choose its columns, and their order.
  const columns = (one: Page) => one.getByRole("columnheader");
  await expect(columns(page)).toHaveText(
    ["Nom", "Étape", "Origine", "Responsable", "Créée le", "Modifiée le"],
    SLOW,
  );
  await typed(page, "Montrer").selectOption("Un choix");
  await expect(columns(page)).toHaveText(["Nom", "Étape", "Responsable", "Créée le", "Modifiée le"]);
  await button(page, "Retirer Étape").click();
  await button(page, "Retirer Modifiée le").click();
  await button(page, "Monter Créée le").click();
  await expect(columns(page)).toHaveText(["Nom", "Créée le", "Responsable"]);
  await gridOf(page).getByRole("combobox", { name: "Après « Nom »" }).selectOption("Étape");
  await expect(columns(page)).toHaveText(["Nom", "Créée le", "Responsable", "Étape"]);
  await bar(page, "Enregistrer").click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect(menu(page).getByRole("link", { name: "Opportunités" })).toHaveCount(0);

  // A title is no page: it is made apart. It is always in the menu, with something under it.
  await its(page).getByRole("link", { name: "Nouvelle page", exact: true }).click();
  await page.getByRole("link", { name: "Nouveau titre du menu", exact: true }).click();
  await shows(page, "Nouveau titre du menu");
  await expect(typed(page, "Y figurer")).toHaveCount(0);
  await nameIt(page, "Ventes", "Selling");
  await button(page, "Créer le titre").click();
  await expect(page.getByText("Le titre est créé.")).toBeVisible(SLOW);
  await shows(page, "Ventes");
  await expect(typed(page, "Placée sous")).toHaveCount(0);
  await expect(menu(page).getByText("Ventes", { exact: true })).toHaveCount(0);

  await its(page).getByRole("link", { name: "Opportunités" }).click();
  await shows(page, "Opportunités");
  await typed(page, "Y figurer").selectOption("Oui");
  await typed(page, "Placée sous").selectOption("Ventes");
  await bar(page, "Enregistrer").click();
  const branch = (one: Page) => one.getByRole("navigation", { name: "Ventes", exact: true });
  await expect(branch(page).getByRole("link")).toHaveText(["Opportunités"], SLOW);
  await expect(menu(page).getByText("Ventes", { exact: true })).toBeVisible();
  await expect(menu(page).getByRole("link", { name: "Ventes", exact: true })).toHaveCount(0);

  // Then a page after it, there. It has a link to the list.
  await its(page).getByRole("link", { name: "Suivi", exact: true }).click();
  await shows(page, "Suivi");
  await typed(page, "Placée sous").selectOption("Ventes");
  await expect(typed(page, "Placée après").locator("option")).toHaveText([
    "À la fin",
    "Opportunités",
  ]);
  await typed(page, "Placée après").selectOption("Opportunités");
  await page.locator(".arrange-add").click();
  await button(page, "Lien vers une page").click();
  await gridOf(page).getByRole("radio", { name: /^Opportunités/ }).check();
  await button(page, "Ajouter à la page").click();
  await expect(typed(page, "Page ouverte")).toHaveValue("m_sales:page:deals", SLOW);
  await typed(page, "Texte du lien").fill("Toutes les affaires");
  await bar(page, "Enregistrer").click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect(branch(page).getByRole("link")).toHaveText(["Opportunités", "Suivi"], SLOW);

  // The list works as that of any record, and leads back.
  await page.goto(`${recette}/pages/sales/follow_up`);
  await page.getByRole("link", { name: "Toutes les affaires" }).click(SLOW);
  await expect(page.getByRole("heading", { name: "Opportunités", level: 1 })).toBeVisible(SLOW);
  await expect(page.getByText("Saisie en pause.")).toBeVisible(SLOW);
  await expect(page.getByText("ne partent pas en production.")).toBeVisible();
  await expect(columns(page)).toHaveText(["Nom", "Créée le", "Responsable", "Étape"]);
  await page.getByRole("link", { name: "Retour", exact: true }).click();
  await expect(page).toHaveURL(/follow_up$/);

  // On a phone, the menu is one line, and the page is no wider than the screen.
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(menu(page).getByRole("link", { name: "Opportunités" })).toBeVisible();
  await expect
    .poll(() => page.evaluate(() => document.documentElement.scrollWidth - innerWidth))
    .toBeLessThanOrEqual(0);
  await page.setViewportSize({ width: 1280, height: 720 });

  // Without a right to the page, there is no link, nor any title.
  const seller = await pageOf(browser, lea);
  await seller.goto(`${recette}/pages/sales/follow_up`);
  await expect(seller.getByRole("heading", { name: "Suivi", level: 1 })).toBeVisible(SLOW);
  await expect(seller.getByRole("link", { name: "Toutes les affaires" })).toHaveCount(0);
  await expect(branch(seller).getByRole("link")).toHaveText(["Suivi"]);
  await seller.close();

  // What a page leads to is not deleted.
  await page.goto(`${module}/pages/deals`);
  await button(page, "Supprimer la page").click(SLOW);
  const dialog = page.getByRole("dialog", { name: "Supprimer « Opportunités » ?" });
  await dialog.getByRole("button", { name: "Supprimer la page", exact: true }).click();
  await expect(dialog).toContainText("Suivi", SLOW);
  await dialog.getByRole("button", { name: "Annuler" }).click();

  // Without its title, what was under it is on the first level.
  await its(page).getByRole("link", { name: /^Ventes/ }).click();
  await button(page, "Supprimer le titre").click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer le titre" }).click();
  await expect(branch(page)).toHaveCount(0, SLOW);
  await expect(menu(page).getByRole("link", { name: "Opportunités" })).toBeVisible();

  // Its search is its own, in the address: there can be several lists on a page.
  await inCopy("POST", "/environments/batch/close", { name: "Pages" });
  await inCopy("POST", "/records/sales/deal", { name: "Usine", assigned_user_id: null });
  await page.goto(`${recette}/pages/sales/deals`);
  await expect(page.getByRole("link", { name: "Usine", exact: true })).toBeVisible(SLOW);
  await page.getByRole("searchbox").fill("rien de tel");
  await expect(page).toHaveURL(/list\.recherche=/);
  await expect(page.getByRole("link", { name: "Usine", exact: true })).toHaveCount(0, SLOW);
  await page.getByRole("button", { name: "Effacer les filtres" }).click();
  await expect(page.getByRole("link", { name: "Usine", exact: true })).toBeVisible(SLOW);
  await page.close();
});
