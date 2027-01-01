import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3129";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

// One after the other: each has the address, and an empty CRM.
test.describe.configure({ mode: "default" });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeEach(async () => {
  git = await startGit();
  stop = await startEmpty("removal", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterEach(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const moduleChoice = (page: Page) => page.getByRole("combobox", { name: "Module", exact: true });
const inMenu = (page: Page, name: string) =>
  page.getByRole("navigation").first().getByRole("link", { name, exact: true });

const LINES = "m_sales.opportunity__lines";
const DEALS = "/records/sales/opportunity";

test("a module is archived, looked at and restored, then one of its objects is erased", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, production, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const live = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(production.id, method, path, body);
  const recette = `${HOME}/${copy.slug}`;
  const norelie = `${HOME}/${production.slug}`;
  const named = (key: string, name: string) => ({ key, labels: { fr: name } });
  const module = (key: string, name: string, needs: string[]) => ({
    ...named(key, name),
    descriptions: {},
    needs,
  });
  const closed = (name: string) =>
    inCopy<{ number: number }>("POST", "/environments/batch/close", { name });
  /** Waits until the production has what the copy was given. */
  const applied = () =>
    expect
      .poll(async () => {
        type Shown = { update: { ended_at: string | null; failure: unknown } | null };
        const { update } = await live<Shown>("GET", "/environments");
        return Boolean(update?.ended_at) && update?.failure === null;
      }, SLOW)
      .toBe(true);

  // « Opportunités » in production, with records, rows, a role and a guard.
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", module("sales", "Opportunités", ["base"]));
  await inCopy("POST", "/schemas/modules/sales/objects", {
    ...named("opportunity", "Opportunité"),
    plurals: { fr: "Opportunités" },
  });
  await inCopy("POST", "/schemas/modules/sales/linked_tables", {
    ...named("lines", "Lignes"),
    object: "m_sales.opportunity",
  });
  const fields = await inCopy<{ id: string }>("PUT", `/schemas/tables/${LINES}`);
  await inCopy("POST", `/schemas/${fields.id}/fields`, {
    ...named("product", "Produit"),
    type: "text",
    multiple: false,
  });
  await inCopy("POST", "/guards", {
    ...named("named_deal", "Affaire nommée"),
    object: "m_sales:opportunity",
    definition: {
      matching: "all",
      conditions: [{ type: "field", field: "name", is: "filled" }],
    },
  });
  await inCopy("POST", "/widgets/pages/sales", {
    ...named("follow_up", "Suivi"),
    in_menu: true,
  });
  const { number: first } = await closed("Opportunités");
  const update = `/environments/${copy.id}/update`;
  await live("POST", update, { version: first, choices: {} });
  await applied();
  for (let i = 1; i <= 24; i++) {
    const deal = await live<{ id: string }>("POST", DEALS, {
      name: `Refonte ${i}`,
      assigned_user_id: null,
    });
    for (const product of i % 2 ? ["Maquette", "Pose", "Suivi"] : []) {
      await live("POST", `/linked/${LINES}/${deal.id}`, { extended: { product } });
    }
  }

  // In production, nothing can be deleted: the screen leads to the environments.
  const page = await pageOf(browser, all.token);
  await page.goto(`${norelie}/objets/nos-modules/sales`);
  await shows(page, "Opportunités");
  await expect(inMenu(page, "Suivi")).toBeVisible();
  await expect(button(page, "Supprimer")).toHaveCount(0);
  await expect(gridOf(page).getByText("Un module se crée et se change dans")).toBeVisible();
  await expect(gridOf(page).getByRole("link", { name: "Voir les environnements" })).toBeVisible();

  // Another module needs it: refused, with its name.
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", module("quotes", "Devis", ["sales"]));
  await page.goto(`${recette}/objets/nos-modules/sales`);
  await shows(page, "Opportunités");
  await button(page, "Supprimer").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("Le module « Devis » a besoin de celui-ci.")).toBeVisible(SLOW);
  await expect(dialog.getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Fermer" }).click();

  // An empty one goes with nothing else.
  await moduleChoice(page).selectOption("Devis");
  await shows(page, "Devis");
  await button(page, "Supprimer").click();
  await expect(dialog.getByText("Rien d'autre ne part avec.")).toBeVisible(SLOW);
  await dialog.getByRole("button", { name: "Supprimer" }).click();
  await expect(moduleChoice(page).getByRole("option", { name: "Devis" })).toHaveCount(0, SLOW);

  // Nothing is archived yet: the title is not there. What goes is told, the guards by name.
  await page.goto(`${recette}/objets/nos-modules/sales`);
  await shows(page, "Opportunités");
  await expect(page.locator("optgroup")).toHaveCount(0);
  await button(page, "Supprimer").click();
  await expect(dialog.getByRole("heading", { name: "Supprimer « Opportunités » ?" })).toBeVisible();
  for (const name of ["Opportunité", "Lignes", "Produit", "Affaire nommée", "Suivi"]) {
    await expect(dialog.getByText(name, { exact: true })).toBeVisible(SLOW);
  }
  await dialog.getByRole("button", { name: "Supprimer" }).click();
  await expect(dialog).toHaveCount(0, SLOW);
  await expect(moduleChoice(page).getByRole("option", { name: "Opportunités" })).toHaveCount(0);
  await expect(inMenu(page, "Suivi")).toHaveCount(0);
  await closed("Sans les opportunités");

  // The production has records: nothing goes without an answer.
  await page.goto(`${norelie}/reglages/environnements/${copy.id}/production`);
  const asked = page.getByRole("group", { name: /La production contient/ });
  await expect(asked).toBeVisible(SLOW);
  await expect(
    asked.getByText("La production contient 24 opportunités et 36 lignes"),
  ).toBeVisible();
  const put = page.getByRole("button", { name: "Mettre en production" });
  /** Once the server has started, and not with what the previous time gave. */
  async function puts() {
    await put.click();
    await expect(page).toHaveURL(/environnements$/, SLOW);
    await applied();
  }
  await expect(put).toBeDisabled();
  await asked.getByRole("radio", { name: /Archiver/ }).check();
  await expect(put).toBeEnabled();
  await puts();

  // Archived in production: only there, looked at, and nothing to restore it.
  await page.goto(`${norelie}/objets`);
  await expect(moduleChoice(page)).toBeVisible(SLOW);
  await expect(inMenu(page, "Suivi")).toHaveCount(0);
  await expect(page.locator("optgroup")).toHaveAttribute("label", "Archivés");
  await moduleChoice(page).selectOption("Opportunités");
  await shows(page, "Opportunités");
  await expect(gridOf(page).getByText("Archivé. Ses données sont gardées.")).toBeVisible();
  await expect(gridOf(page).getByText("Un module se rétablit dans un")).toBeVisible();
  await expect(button(page, "Rétablir")).toHaveCount(0);
  await expect(button(page, "Supprimer pour de bon")).toHaveCount(0);

  // In the copy, without a batch, the screen offers to open one.
  await page.goto(`${recette}/objets/archives/sales`);
  await shows(page, "Opportunités");
  await expect(
    gridOf(page).getByText("Archivé. Ses données sont gardées en production."),
  ).toBeVisible();
  await expect(gridOf(page).getByText("Claire Morvan")).toBeVisible();
  await expect(gridOf(page).getByText("24", { exact: true })).toBeVisible();
  await expect(gridOf(page).getByText("36", { exact: true })).toBeVisible();
  await expect(page.getByText("Rien ne se modifie tant qu'il est archivé.")).toBeVisible();
  await expect(gridOf(page).getByRole("textbox")).toHaveCount(0);
  await expect(button(page, "Rétablir")).toHaveCount(0);
  await expect(gridOf(page).getByText("Pour le rétablir, commencez à")).toBeVisible();
  await button(page, "Modifier les réglages").click();
  await expect(button(page, "Rétablir")).toBeVisible(SLOW);

  // Its key is taken: the refusal leads to it.
  await page.goto(`${recette}/objets/nouveau-module`);
  await shows(page, "Nouveau module");
  await nameIt(page, "Ventes", "Sales");
  await button(page, "Créer le module").click();
  await expect(gridOf(page).getByText("Un module archivé a déjà cette clé.")).toBeVisible(SLOW);
  await gridOf(page).getByRole("link", { name: "Voir le module archivé" }).click();
  // What was typed is lost: someone says so.
  await page.getByRole("dialog").getByRole("button", { name: /Quitter/ }).click();
  await shows(page, "Opportunités");

  // « Supprimer pour de bon » says what will be lost. Not this time.
  await button(page, "Supprimer pour de bon").click();
  await expect(
    dialog.getByText("la production perdra 24 opportunités et 36 lignes"),
  ).toBeVisible(SLOW);
  await dialog.getByRole("button", { name: "Annuler" }).click();

  await button(page, "Rétablir").click();
  await expect(
    dialog.getByText("La production retrouvera 24 opportunités et 36 lignes"),
  ).toBeVisible(SLOW);
  await dialog.getByRole("button", { name: "Rétablir" }).click();
  await shows(page, "Opportunités");
  await expect(gridOf(page).getByText("Le module est rétabli.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Enregistré", exact: true })).toBeVisible();
  await expect(page.locator("optgroup")).toHaveCount(0);
  await closed("Les opportunités reviennent");
  await page.goto(`${norelie}/reglages/environnements/${copy.id}/production`);
  await expect(
    page.getByText("La production retrouve 24 opportunités et 36 lignes, avec leur historique."),
  ).toBeVisible(SLOW);
  await puts();
  await page.goto(norelie);
  await expect(inMenu(page, "Suivi")).toBeVisible(SLOW);
  await page.goto(`${norelie}/fiches/sales/opportunity`);
  await expect(page.getByRole("link", { name: "Refonte 24", exact: true })).toBeVisible(SLOW);

  // An object alone: archived below the others of its module, then erased for good.
  await inCopy("POST", "/environments/batch");
  await page.goto(`${recette}/objets/m_sales%3Aopportunity`);
  await shows(page, "Opportunités");
  await button(page, "Supprimer").click();
  await expect(dialog.getByText("Lignes", { exact: true })).toBeVisible(SLOW);
  await dialog.getByRole("button", { name: "Supprimer" }).click();
  await expect(gridOf(page).getByText("Aucun objet").or(page.getByText("n'a pas encore d'objet"))).toBeVisible(SLOW);
  await closed("Sans l'objet");
  await page.goto(`${norelie}/reglages/environnements/${copy.id}/production`);
  await asked.getByRole("radio", { name: /Archiver/ }).check(SLOW);
  await puts();
  await inCopy("POST", "/environments/batch");
  await page.goto(`${recette}/objets/nos-modules/sales`);
  const aside = page.getByRole("list", { name: "Archivés" });
  await aside.getByRole("link", { name: "Opportunité", exact: true }).click(SLOW);
  await expect(button(page, "Rétablir")).toBeVisible(SLOW);
  await button(page, "Supprimer pour de bon").click();
  await dialog.getByRole("button", { name: "Supprimer pour de bon" }).click();
  await expect(aside).toHaveCount(0, SLOW);
  await closed("Sans les données");
  await page.goto(`${norelie}/reglages/environnements/${copy.id}/production`);
  await expect(asked.getByRole("radio", { name: /Archiver/ })).toBeDisabled(SLOW);
  await expect(put).toBeDisabled();
  await asked.getByRole("radio", { name: /Supprimer pour de bon/ }).check();
  await puts();
  await page.goto(`${norelie}/objets/nos-modules/sales`);
  await shows(page, "Opportunités");
  await expect(aside).toHaveCount(0);
});

test("a module comes back with the archived one that it needs", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, production, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const module = (key: string, name: string, needs: string[]) => ({
    key,
    labels: { fr: name },
    descriptions: {},
    needs,
  });
  const page = await pageOf(browser, all.token);
  const toProduction = async (name: string, archive: string[]) => {
    await inCopy("POST", "/environments/batch/close", { name });
    await page.goto(
      `${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`,
    );
    const put = page.getByRole("button", { name: "Mettre en production" });
    await expect(put).toBeVisible(SLOW);
    await expect(page.getByRole("radio", { name: /Archiver/ })).toHaveCount(archive.length);
    for (const held of archive) {
      const asked = page.getByRole("group", { name: `La production contient ${held} : que faire ?` });
      await asked.getByRole("radio", { name: /Archiver/ }).check();
    }
    await put.click();
    await expect(page).toHaveURL(/environnements$/, SLOW);
    await expect
      .poll(async () => {
        type Shown = { update: { ended_at: string | null; failure: unknown } | null };
        const { update } = await claire<Shown>(production.id, "GET", "/environments");
        return Boolean(update?.ended_at) && update?.failure === null;
      }, SLOW)
      .toBe(true);
  };

  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", module("sales", "Opportunités", []));
  await inCopy("POST", "/schemas/modules", module("quotes", "Devis", ["sales"]));
  await inCopy("POST", "/schemas/modules", module("empty", "Essai", []));
  for (const [key, object, name] of [
    ["sales", "opportunity", "Opportunité"],
    ["quotes", "quote", "Devis"],
    ["empty", "trial", "Essai"],
  ]) {
    const names = { labels: { fr: name }, plurals: { fr: name } };
    await inCopy("POST", `/schemas/modules/${key}/objects`, { key: object, ...names });
  }
  await toProduction("Trois modules", []);
  for (const path of ["sales/opportunity", "quotes/quote"]) {
    const record = { name: "Refonte", assigned_user_id: null };
    await claire(production.id, "POST", `/records/${path}`, record);
  }

  // Nothing is asked for the one without a record.
  await inCopy("POST", "/environments/batch");
  await inCopy("DELETE", "/schemas/modules/empty");
  await toProduction("Sans l'essai", []);
  await inCopy("POST", "/environments/batch");
  await inCopy("DELETE", "/schemas/modules/quotes");
  await inCopy("DELETE", "/schemas/modules/sales");
  await toProduction("Sans les deux", ["1 devis", "1 opportunité"]);

  await inCopy("POST", "/environments/batch");
  await page.goto(`${HOME}/${copy.slug}/objets/archives/quotes`);
  await shows(page, "Devis");
  await expect(page.locator("optgroup").getByRole("option")).toHaveText(["Devis", "Opportunités"]);
  await button(page, "Rétablir").click();
  const dialog = page.getByRole("dialog");
  await expect(
    dialog.getByText("« Devis » a besoin de « Opportunités », archivé aussi."),
  ).toBeVisible(SLOW);
  await expect(dialog.getByText(/sans aucune fiche\s: .*«\sDevis\s».*«\sOpportunité\s»/)).toBeVisible();
  await dialog.getByRole("button", { name: "Rétablir les deux" }).click();
  await expect(gridOf(page).getByText("Le module est rétabli.")).toBeVisible(SLOW);
  await expect(page.locator("optgroup")).toHaveCount(0);
  await expect(moduleChoice(page).getByRole("option", { name: "Opportunités" })).toHaveCount(1);
});
