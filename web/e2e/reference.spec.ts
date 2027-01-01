import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3125";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("reference", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const lineOf = (page: Page, name: string) => page.locator("tbody tr", { hasText: name });
const EMPTY = "Aucune. Cet objet arrivera vide en production.";


test("records are typed with a module, delivered, then corrected without undoing what people did", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, production, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const inProduction = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(production.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", {
    key: "shop",
    labels: { fr: "Boutique" },
    descriptions: {},
    needs: [],
  });
  await inCopy("POST", "/schemas/modules/shop/objects", {
    key: "product",
    labels: { fr: "Produit" },
    plurals: { fr: "Produits" },
  });
  const schema = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_shop.product");
  const field = (key: string, name: string, type: string, others = {}) =>
    inCopy("POST", `/schemas/${schema.id}/fields`, { key, labels: { fr: name }, type, required: false, multiple: false, ...others });
  await field("price", "Prix", "number", { required: true, minimum: 0 });
  await field("tags", "Mots", "text", { multiple: true });
  const recette = `${HOME}/${copy.slug}`;
  const home = `${HOME}/${production.slug}`;

  // None yet, then a first one, on the page of the object.
  const page = await pageOf(browser, all.token);
  await page.goto(`${recette}/objets/m_shop%3Aproduct`);
  await shows(page, "Produits");
  await page.getByRole("link", { name: "Données de référence (0)" }).click();
  await expect(page.getByText(EMPTY)).toBeVisible();
  await page.getByRole("link", { name: "＋ Ajouter une donnée" }).click();
  await shows(page, "Ajouter une donnée");
  await typed(page, "Nom").fill("Abonnement Essentiel");
  await button(page, "Ajouter").last().click();
  await expect(gridOf(page).getByText("À remplir.")).toBeVisible();
  await typed(page, "Prix").fill("-1");
  await button(page, "Ajouter").last().click();
  await expect(typed(page, "Prix")).toHaveAttribute("aria-invalid", "true");
  await typed(page, "Prix").fill("29");
  await gridOf(page).getByRole("button", { name: /^Ajouter.*Mots/ }).click();
  await typed(page, "Mots 1").fill("web");
  await button(page, "Ajouter").last().click();
  await shows(page, "Abonnement Essentiel");
  await expect(gridOf(page).getByText("La donnée est ajoutée.")).toBeVisible();
  await expect(lineOf(page, "Abonnement Essentiel")).toContainText("29");
  await expect(lineOf(page, "Abonnement Essentiel")).toContainText("web");
  await expect(page.getByRole("link", { name: "Données de référence (1)" })).toBeVisible();

  // By keyboard, on a phone.
  const phone = await pageOf(browser, all.token);
  await phone.setViewportSize({ width: 390, height: 844 });
  const fits = () =>
    expect
      .poll(() => phone.evaluate(() => document.documentElement.scrollWidth - innerWidth))
      .toBeLessThanOrEqual(0);
  await phone.goto(`${recette}/objets/m_shop%3Aproduct/donnees`);
  await phone.getByRole("link", { name: "＋ Ajouter une donnée" }).focus();
  await phone.keyboard.press("Enter");
  await shows(phone, "Ajouter une donnée");
  await typed(phone, "Nom").focus();
  await phone.keyboard.type("Abonnement Équipe");
  // Past the heading of the group.
  await phone.keyboard.press("Tab");
  await phone.keyboard.press("Tab");
  await expect(typed(phone, "Prix")).toBeFocused();
  await phone.keyboard.type("79");
  await phone.keyboard.press("Enter");
  await shows(phone, "Abonnement Équipe");
  await fits();
  await phone.close();
  await inCopy("POST", "/schemas/modules/shop/objects/product/reference", {
    name: "Formation",
    extended: { price: 450 },
  });

  // Nothing typed is lost by going elsewhere by mistake.
  await page.reload();
  await shows(page, "Abonnement Essentiel");
  await typed(page, "Prix").fill("31");
  await lineOf(page, "Formation").click();
  await page.getByRole("dialog").getByRole("button", { name: "Continuer la saisie" }).click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await expect(lineOf(page, "Abonnement Essentiel")).toContainText("31");

  // The list of this environment says where each record comes from.
  await inCopy("POST", "/environments/batch/close", { name: "Boutique" });
  await inCopy("POST", "/records/shop/product", {
    name: "Essai de Claire",
    assigned_user_id: null,
    extended: { price: 1 },
  });
  const list = `${recette}/fiches/shop/product`;
  await page.goto(list);
  await expect(page.getByText("Ce que vous faites ici ne change rien en production.")).toBeVisible(SLOW);
  await expect(lineOf(page, "Essai de Claire").getByText("Test", { exact: true })).toBeVisible();
  await lineOf(page, "Formation").click();
  await expect(page.getByText("Fiche livrée par le module « Boutique ».")).toBeVisible();
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await page.getByLabel("Prix").fill("460");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByText("Cette fiche a été changée ici, en test.")).toBeVisible();
  await page.goto(list);
  await expect(lineOf(page, "Formation").getByText("Modifiée en test")).toBeVisible(SLOW);
  await expect(lineOf(page, "Abonnement Essentiel").getByText("Module", { exact: true })).toBeVisible();

  // Three of them go to production, not the one made in test.
  const update = `${home}/reglages/environnements/${copy.id}/production`;
  const apply = async () => {
    const put = page.getByRole("button", { name: "Mettre en production", exact: true });
    await put.click();
    await expect(put).toHaveCount(0, { timeout: 60_000 });
  };
  await page.goto(update);
  const arriving = page.locator("section", { hasText: "Fiches livrées par les modules" });
  await expect(arriving).toContainText("3 ajoutées", SLOW);
  await expect(arriving).toContainText("Les fiches de test restent dans");
  await expect(arriving.getByText("Essai de Claire")).toHaveCount(0);
  await apply();
  const products = `${home}/fiches/shop/product`;
  await page.goto(products);
  await expect(lineOf(page, "Formation")).toContainText("450", SLOW);
  await expect(page.locator("tbody tr")).toHaveCount(3);
  await expect(page.getByRole("columnheader", { name: "Origine" })).toHaveCount(0);

  // Changed by the company, then as the module has it again.
  await lineOf(page, "Formation").click();
  await expect(page.getByText("Fiche livrée par le module « Boutique ».")).toBeVisible();
  const record = page.url();
  const change = async () => {
    await page.goto(record);
    await page.getByRole("link", { name: "Modifier", exact: true }).click(SLOW);
    await page.getByLabel("Prix").fill("520");
    await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
    await expect(page.getByText("Vous avez changé cette fiche.")).toBeVisible();
  };
  await change();
  await expect(page.locator(".banner", { hasText: "Dans le module" })).toContainText("Prix : 450");
  await page.getByRole("button", { name: "Reprendre la version du module" }).click();
  await expect(page.getByText("Vous avez changé cette fiche.")).toHaveCount(0);
  await expect(page.getByText("450 → 520")).toBeVisible();
  await expect(page.getByText("520 → 450")).toBeVisible();
  await change();

  // Read there, changed only in an environment.
  await page.goto(`${home}/objets/m_shop%3Aproduct/donnees`);
  await expect(page.getByRole("link", { name: "＋ Ajouter une donnée" })).toHaveCount(0);
  await lineOf(page, "Formation").click(SLOW);
  await shows(page, "Formation");
  await expect(gridOf(page).getByText("s'ajoute et se change dans un environnement")).toBeVisible();
  await expect(typed(page, "Prix")).toHaveCount(0);

  // A new version: one more, one corrected, one removed, and one that people changed.
  await inCopy("POST", "/environments/batch");
  const reference = "/schemas/modules/shop/objects/product/reference";
  const [, team, course] = await inCopy<{ id: string }[]>("GET", reference);
  await inCopy("POST", reference, { name: "Maintenance", extended: { price: 99 } });
  await inCopy("PUT", `${reference}/${team!.id}`, { name: "Abonnement Équipe", extended: { price: 85 } });
  await inCopy("PUT", `${reference}/${course!.id}`, { name: "Formation", extended: { price: 480 } });
  await page.goto(`${recette}/objets/m_shop%3Aproduct/donnees`);
  await lineOf(page, "Abonnement Essentiel").click(SLOW);
  await button(page, "Retirer du module").click();
  const dialog = page.getByRole("dialog", { name: "Retirer « Abonnement Essentiel » du module ?" });
  await expect(dialog).toContainText("La fiche déjà en production y reste.");
  await dialog.getByRole("button", { name: "Retirer du module" }).click();
  await expect(page.getByText("ne fait plus partie du module")).toBeVisible();
  await expect(page.getByRole("link", { name: "Données de référence (3)" })).toBeVisible();
  await inCopy("POST", "/environments/batch/close", { name: "Boutique 2" });
  await page.goto(update);
  await expect(arriving).toContainText("1 ajoutéeMaintenance", SLOW);
  await expect(arriving).toContainText("1 corrigéeAbonnement Équipe, Prix : 79 → 85");
  await expect(arriving).toContainText("1 gardée, car vous l'avez changéeFormation, Prix : 520");
  await apply();
  await page.goto(products);
  await expect(lineOf(page, "Équipe")).toContainText("85", SLOW);
  await expect(lineOf(page, "Formation")).toContainText("520");
  await expect(lineOf(page, "Abonnement Essentiel")).toContainText("31");
  await expect(lineOf(page, "Maintenance")).toContainText("99");

  // Archived there, one does not come back.
  await lineOf(page, "Maintenance").click();
  await page.getByRole("button", { name: "Archiver", exact: true }).click();
  await expect(page.getByText("Une nouvelle version du module ne la fait pas revenir.")).toBeVisible();
  const { total } = await inProduction<{ total: number }>("GET", "/records/shop/product");
  expect(total).toBe(3);
  await page.close();
});
