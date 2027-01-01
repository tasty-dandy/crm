import type { Page } from "@playwright/test";
import { expect, nameIt, test, act } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3139";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("linked", ADDRESS, {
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
const sectionOf = (page: Page, name: string) =>
  page.locator("section.card", { has: page.getByRole("heading", { name, exact: true }) });

const CONTRACTS = "m_sales.base__accounts__contracts";

test("tables are linked to an object of a module and to the accounts, then filled in the records", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, production, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const reader = await member(all, "Inès", ["accounts.read"]);
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);

  // No module at all: the screen says so, and offers to make one.
  await page.goto(`${recette}/objets/account`);
  await shows(page, "Comptes");
  await act(page, "Ajouter une table liée");
  await shows(page, "Nouvelle table liée");
  await expect(gridOf(page).getByText("aucun n'a coché « Module de base »")).toBeVisible();
  await expect(gridOf(page).getByRole("link", { name: "Nouveau module" })).toBeVisible();

  // One that did not tick the base module: it leads to where this is ticked.
  const module = (needs: string[]) => ({ labels: { fr: "Ventes" }, descriptions: {}, needs });
  await inCopy("POST", "/schemas/modules", { key: "sales", ...module([]) });
  await page.reload();
  await shows(page, "Nouvelle table liée");
  await button(page, "Ventes").click();
  await shows(page, "Ventes");
  await expect(gridOf(page).getByText("Ce qu'il en utilise")).toHaveCount(0);
  await gridOf(page).getByRole("checkbox", { name: "Module de base", exact: true }).check();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect(gridOf(page).getByText("Ce qu'il en utilise")).toBeVisible();
  await expect(button(page, "Comptes Rien")).toBeVisible();
  await expect(button(page, "Contacts Rien")).toBeVisible();

  // The only module that can have it is already chosen.
  await page.goto(`${recette}/objets/account/nouvelle-table`);
  await shows(page, "Nouvelle table liée");
  await expect(typed(page, "Module")).toHaveValue("sales");
  await nameIt(page, "Adresses", "Addresses");
  await button(page, "Créer la table").click();
  await expect(gridOf(page).getByText("La clé « addresses » est déjà celle de")).toBeVisible();
  await nameIt(page, "Contrats", "Contracts");
  await expect(gridOf(page).getByText("contracts", { exact: true })).toBeVisible();
  await expect(gridOf(page).getByText("Dans celui de la fiche (compte)")).toBeVisible();
  await button(page, "Créer la table").click();
  await shows(page, "Contrats");
  await expect(gridOf(page).getByText("La table est créée.")).toBeVisible();
  await expect(gridOf(page).getByText("Ventes", { exact: true })).toBeVisible();

  // Its fields, like those of the addresses.
  await act(page, "Ajouter un champ");
  await shows(page, "Nouveau champ");
  await nameIt(page, "Numéro", "Number");
  await typed(page, "Obligatoire").selectOption("Oui");
  await button(page, "Créer le champ").click();
  await expect(gridOf(page).getByText("Le champ « Numéro » est créé.")).toBeVisible(SLOW);

  // On an object of the module: nothing to choose.
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "opportunity",
    labels: { fr: "Opportunité" },
    plurals: { fr: "Opportunités" },
  });
  await page.goto(`${recette}/objets/m_sales%3Aopportunity`);
  await shows(page, "Opportunités");
  await act(page, "Ajouter une table liée");
  await shows(page, "Nouvelle table liée");
  await expect(typed(page, "Module")).toHaveCount(0);
  await nameIt(page, "Lignes", "Lines");
  await button(page, "Créer la table").click();
  await shows(page, "Lignes");
  await expect(gridOf(page).getByText("Table liée", { exact: true }).first()).toBeVisible();

  // What the module uses, and what keeps the base module ticked.
  await page.goto(`${recette}/objets/nos-modules/sales`);
  await shows(page, "Ventes");
  await expect(button(page, "Comptes Table liée « Contrats »")).toBeVisible();
  await expect(button(page, "Contacts Rien")).toBeVisible();
  await gridOf(page).getByRole("checkbox", { name: "Module de base", exact: true }).uncheck();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("la table « Contrats »")).toBeVisible();
  await page.goto("about:blank");

  // A table without field says where to add them.
  const lines = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_sales.opportunity__lines");
  await inCopy("POST", "/environments/batch/close", { name: "Tables" });
  const deal = await inCopy<{ id: string }>("POST", "/records/sales/opportunity", {
    name: "Refonte du site",
    assigned_user_id: null,
    extended: {},
  });
  await page.goto(`${recette}/fiches/sales/opportunity/${deal.id}`);
  const itsLines = sectionOf(page, "Lignes");
  await expect(itsLines.getByText("n'a pas encore de champ")).toBeVisible(SLOW);
  await inCopy("POST", "/environments/batch");
  const field = (key: string, name: string, type: string, others = {}) =>
    inCopy("POST", `/schemas/${lines.id}/fields`, { key, labels: { fr: name }, type, required: false, multiple: false, ...others });
  await field("product", "Produit", "text", { required: true });
  await field("quantity", "Quantité", "number", { minimum: 1 });
  const preset = { target: "m_sales.opportunity__lines", labels: { fr: "Abonnement" }, fields: {}, extended: { product: { mode: "constant", value: "Abonnement" } } };
  await inCopy("POST", "/environments/batch/close", { name: "Ventes" });

  // Added, changed, removed: the history tells it with the record.
  await page.reload();
  await expect(itsLines.getByText("Aucune ligne. Ajoutez la première.")).toBeVisible(SLOW);
  await itsLines.getByRole("button", { name: "Ajouter une ligne à « Lignes »" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Quantité").fill("0");
  await dialog.getByRole("button", { name: "Enregistrer la ligne" }).click();
  await expect(dialog.getByLabel("Produit")).toHaveAttribute("aria-invalid", "true");
  await dialog.getByLabel("Produit").fill("Abonnement");
  await dialog.getByRole("button", { name: "Enregistrer la ligne" }).click();
  await expect(dialog.getByLabel("Quantité")).toHaveAttribute("aria-invalid", "true");
  await expect(dialog.getByLabel("Produit")).not.toHaveAttribute("aria-invalid", "true");
  await dialog.getByLabel("Quantité").fill("12");
  await dialog.getByRole("button", { name: "Enregistrer la ligne" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(itsLines.getByRole("listitem")).toContainText("Abonnement");
  await expect(itsLines.getByRole("listitem")).toContainText("12");
  await expect(page.getByText("a ajouté une ligne à « Lignes »")).toBeVisible();
  await itsLines.getByRole("button", { name: "Abonnement", exact: true }).click();
  await dialog.getByLabel("Quantité").fill("15");
  await dialog.getByRole("button", { name: "Enregistrer la ligne" }).click();
  await expect(page.getByText("Quantité : 12 → 15")).toBeVisible();

  // On a phone, by keyboard.
  const phone = await pageOf(browser, all.token);
  await phone.setViewportSize({ width: 390, height: 844 });
  await phone.goto(`${recette}/fiches/sales/opportunity/${deal.id}`);
  await sectionOf(phone, "Lignes").getByRole("button", { name: "Ajouter une ligne à « Lignes »" }).focus(SLOW);
  await phone.keyboard.press("Enter");
  await phone.getByRole("dialog").getByLabel("Produit").focus();
  await phone.keyboard.type("Formation");
  await phone.keyboard.press("Tab");
  await phone.keyboard.type("3");
  await phone.screenshot({ path: test.info().outputPath("telephone.png") });
  await phone.keyboard.press("Enter");
  await expect(phone.getByRole("dialog")).toHaveCount(0);
  await expect(sectionOf(phone, "Lignes").getByRole("listitem")).toHaveCount(2);
  await expect
    .poll(() => phone.evaluate(() => document.documentElement.scrollWidth - innerWidth))
    .toBeLessThanOrEqual(0);
  await phone.close();

  // As it was before, then archived: only read.
  const before = await inCopy<{ occurred_at: string; kind: string }[]>("GET", `/records/sales/opportunity/${deal.id}/history`);
  const created = before.at(-1)!;
  await page.goto(`${recette}/fiches/sales/opportunity/${deal.id}?at=${encodeURIComponent(created.occurred_at)}`);
  await expect(itsLines.getByText("Aucune ligne.")).toBeVisible(SLOW);
  await expect(itsLines.getByRole("button")).toHaveCount(0);
  await page.goto(`${recette}/fiches/sales/opportunity/${deal.id}`);
  await itsLines.getByRole("button", { name: "Retirer la ligne « Formation »" }).click(SLOW);
  await dialog.getByRole("button", { name: "Retirer la ligne" }).click();
  await expect(page.getByText("a retiré une ligne de « Lignes »")).toBeVisible();
  await expect(itsLines.getByRole("listitem")).toHaveCount(1);
  await page.getByRole("button", { name: "Archiver", exact: true }).click();
  await expect(itsLines.getByRole("button")).toHaveCount(0);
  await expect(itsLines.getByRole("listitem")).toContainText("Abonnement");

  // Those of an account come after its own sections. A preset fills them.
  await inCopy("POST", "/environments/batch");
  const { id } = await inCopy<{ id: string }>("POST", "/presets", preset);
  const profiles = await inCopy<{ id: string; name: string }[]>("GET", "/profiles");
  for (const profile of profiles) {
    await inCopy("PUT", `/presets/profiles/${profile.id}`, [{ preset_id: id, is_default: true }]);
  }
  await inCopy("POST", "/environments/batch/close", { name: "Presets" });
  const other = await inCopy<{ id: string }>("POST", "/records/sales/opportunity", {
    name: "Migration",
    assigned_user_id: null,
    extended: {},
  });
  await page.goto(`${recette}/fiches/sales/opportunity/${other.id}`);
  await itsLines.getByRole("button", { name: "Ajouter une ligne à « Lignes »" }).click(SLOW);
  await expect(dialog.getByLabel("Produit")).toHaveValue("Abonnement");

  const account = await inCopy<{ id: string }>("POST", "/accounts", { name: "Aciéries Durand", status: "customer" });
  await page.goto(`${recette}/comptes/${account.id}`);
  const contracts = sectionOf(page, "Contrats");
  await contracts.getByRole("button", { name: "Ajouter une ligne à « Contrats »" }).click(SLOW);
  await dialog.getByLabel("Numéro").fill("C-1");
  await dialog.getByRole("button", { name: "Enregistrer la ligne" }).click();
  await expect(contracts.getByRole("listitem")).toContainText("C-1");
  const headings = await page.locator("main h2").allTextContents();
  expect(headings.indexOf("Contrats")).toBeGreaterThan(headings.indexOf("Adresses"));
  await page.close();

  // Without the right to change accounts, the lines are only read.
  const ines = await pageOf(browser, reader);
  await ines.goto(`${recette}/comptes/${account.id}`);
  await expect(sectionOf(ines, "Contrats").getByRole("listitem")).toContainText("C-1", SLOW);
  await expect(sectionOf(ines, "Contrats").getByRole("button", { name: /^Ajouter/ })).toBeDisabled();
  await ines.goto(`${recette}/objets/account`);
  await shows(ines, "Comptes");
  await button(ines, "Actions").click();
  await expect(ines.getByRole("menuitem")).toHaveText(["Voir les fiches"]);
  await ines.close();

  // In production with the batch.
  const wide = await pageOf(browser, all.token);
  await wide.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(wide.getByText("Table liée : Contrats")).toBeVisible(SLOW);
  const put = wide.getByRole("button", { name: "Mettre en production", exact: true });
  await put.click();
  await expect(put).toHaveCount(0, { timeout: 60_000 });
  const live = await claire<{ table: string }[]>(production.id, "GET", "/schemas/linked_tables");
  expect(live.map(({ table }) => table)).toContain(CONTRACTS);
  await wide.close();
});
