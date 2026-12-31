import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { customize, saved } from "./screens.ts";
import { startEmpty } from "./server.ts";
import { opened } from "./families.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3121";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("own_objects", ADDRESS, {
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
const its = (page: Page) => page.getByRole("navigation", { name: "Objets", exact: true });

test("an object made in a module is used at once like an account", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const labels = { fr: "Ventes" };
  await claire(copy.id, "POST", "/schemas/modules", {
    key: "sales",
    labels,
    descriptions: {},
    needs: [],
  });
  const ines = await member(all, "Inès", ["accounts.read"]);
  const recette = `${HOME}/${copy.slug}`;

  // Made in its module, with what the CRM supplies.
  const page = await pageOf(browser, all.token);
  await page.goto(`${recette}/objets/nos-modules/sales`);
  await expect(page.getByText("Ce module n'a pas encore d'objet.")).toBeVisible(SLOW);
  await page.getByRole("link", { name: "Ajouter un objet", exact: true }).click();
  await shows(page, "Nouvel objet");
  await expect(gridOf(page).getByText("Page, liste, archivage, historique")).toBeVisible();
  await nameIt(page, "Opportunité", "Deal history");
  await typed(page, "Au pluriel").fill("Opportunités");
  await button(page, "Créer l'objet").click();
  await expect(gridOf(page).getByText("La clé « deal_history » est réservée au CRM.")).toBeVisible();
  await nameIt(page, "Opportunité", "Deal");
  await expect(gridOf(page).getByText("deal", { exact: true })).toBeVisible();
  await button(page, "Créer l'objet").click();
  await shows(page, "Opportunités");
  await expect(gridOf(page).getByText("L'objet est créé.")).toBeVisible();
  await expect(its(page).getByRole("link", { name: "Opportunité", exact: true })).toHaveAttribute(
    "aria-current",
    "true",
  );
  // Nothing goes in the menu by itself: its records are opened from here.
  await expect(menu(page).getByRole("link", { name: "Comptes", exact: true })).toBeVisible();
  await expect(menu(page).getByRole("link", { name: "Opportunités", exact: true })).toHaveCount(0);
  await expect(gridOf(page).getByRole("link", { name: "Voir les fiches", exact: true })).toHaveAttribute(
    "href",
    /\/fiches\/sales\/deal$/,
  );

  // Its fields: only the lists of its module, until it needs another one.
  await button(page, "Ajouter un champ").click();
  await shows(page, "Nouveau champ");
  await typed(page, "Type").selectOption("Liste de valeurs");
  const lists = typed(page, "Liste").getByRole("option");
  await expect(lists.filter({ hasText: "Secteurs d'activité" })).toHaveCount(0);
  await typed(page, "Type").selectOption("Nombre");
  await nameIt(page, "Montant", "Amount");
  await button(page, "Créer le champ").click();
  await shows(page, "Montant");

  // Named again: its key stays.
  await its(page).getByRole("link", { name: "Opportunité", exact: true }).click();
  await shows(page, "Opportunités");
  await typed(page, "Au pluriel").fill("Affaires");
  await button(page, "Enregistrer").click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect(gridOf(page).getByText("deal", { exact: true })).toBeVisible();

  // Only for the administrator, until a role opens it.
  const list = `${recette}/fiches/sales/deal`;
  const reader = await pageOf(browser, ines);
  await reader.goto(recette);
  await expect(menu(reader).getByRole("link", { name: "Comptes", exact: true })).toBeVisible(SLOW);
  await reader.goto(list);
  await expect(reader.getByText("Vous n'avez pas le droit de faire cela.")).toBeVisible();
  await page.goto(`${recette}/reglages/roles`);
  await page.getByRole("link", { name: "Rôle de Inès", exact: true }).click();
  await expect(page.getByText("Au départ, seul l'administrateur voit un nouvel objet ou une nouvelle page.")).toBeVisible();
  await page.getByRole("checkbox", { name: "Affaires : voir", exact: true }).check();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByText("Affaires : voir.")).toBeVisible();
  await reader.goto(list);
  await expect(reader.getByRole("heading", { name: "Affaires", exact: true })).toBeVisible();
  await expect(menu(reader).getByRole("link", { name: "Affaires", exact: true })).toHaveCount(0);
  await reader.close();

  // Its list and its records.
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Affaires" });
  await page.goto(list);
  await expect(page.getByRole("heading", { name: "Aucune fiche pour l'instant" })).toBeVisible();
  await page.getByRole("link", { name: "Nouvelle fiche", exact: true }).first().click();
  await page.getByLabel("Nom", { exact: true }).fill("Refonte du site");
  await page.getByRole("button", { name: "Créer la fiche", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Refonte du site", exact: true })).toBeVisible();
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await page.getByLabel(/^Montant/).fill("12000");
  await page.getByRole("button", { name: "Enregistrer la fiche", exact: true }).click();
  await expect(page.getByText("Montant : vide → 12 000")).toBeVisible();
  await page.getByRole("button", { name: "Archiver", exact: true }).click();
  await expect(page.getByText("Fiche archivée.")).toBeVisible();
  await page.getByRole("button", { name: "Annuler", exact: true }).click();
  await expect(page.getByText("Fiche archivée.")).toHaveCount(0);
  const deals = "/records/sales/deal";
  await claire(copy.id, "POST", deals, { name: "Audit", assigned_user_id: null, extended: {} });
  await page.getByRole("link", { name: "Affaires", exact: true }).first().click();
  await expect(page.getByRole("columnheader")).toHaveText([
    "Nom",
    "Montant",
    "Origine",
    "Responsable",
    "Créée le",
    "Modifiée le",
  ]);
  const rows = page.getByRole("rowheader");
  await expect(rows).toHaveText([/Audit/, /Refonte du site/]);
  await page.getByRole("combobox", { name: "Trier" }).selectOption("Nom, de Z à A");
  await expect(rows).toHaveText([/Refonte du site/, /Audit/]);

  // A widget is built in its module, then placed on its page.
  await claire(copy.id, "POST", "/environments/batch");
  await page.goto(`${recette}/objets/m_sales:deal`);
  const widgets = page.getByRole("navigation", { name: "Widgets", exact: true });
  await widgets.getByRole("link", { name: "Nouveau widget" }).click(SLOW);
  await page.getByRole("radio", { name: "Chiffre", exact: true }).check();
  await button(page, "Continuer").click();
  const objects = gridOf(page).getByRole("radio");
  await expect(objects).toHaveCount(1);
  await objects.check();
  await button(page, "Continuer").click();
  await nameIt(page, "Budget", "Budget");
  await typed(page, "Valeur").selectOption("Montant");
  await button(page, "Créer le widget").click();
  await opened(page, "Widgets");
  await expect(widgets.getByRole("link", { name: "Budget", exact: true })).toBeVisible(SLOW);
  await page.goto(list);
  await page.getByRole("link", { name: "Refonte du site", exact: true }).click();
  await customize(page);
  await page.getByRole("button", { name: "Régler « Section sans nom »" }).first().click();
  await button(page, "Widget").click();
  await expect(gridOf(page).getByRole("radiogroup", { name: "Ventes" })).toContainText("Budget");
  await gridOf(page).getByRole("radio", { name: /^Budget/ }).check();
  await button(page, "Ajouter à la fiche").click();
  await saved(page);
  const budget = page.locator(".widget", { hasText: "Budget" });
  await expect(budget).toContainText("12 000", SLOW);
  await expect(page.getByRole("link", { name: "Personnaliser la fiche" })).toBeVisible();
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Budget" });

  // The journal tells it in the words of the company.
  await page.goto(`${recette}/reglages/evenements`);
  await page.getByRole("button", { name: "Voir le détail : Rôle : Modification" }).first().click();
  await expect(page.getByText("Affaires : voir").first()).toBeVisible();
  await page.close();
});
