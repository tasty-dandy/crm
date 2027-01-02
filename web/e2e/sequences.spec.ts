import type { Page } from "@playwright/test";
import { expect, nameIt, test, addIn } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3187";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("sequences", ADDRESS, {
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
const radio = (page: Page, name: string) => gridOf(page).getByRole("radio", { name, exact: true });
const its = (page: Page) => page.getByRole("navigation", { name: "Pages", exact: true });
const band = (page: Page) => page.locator(".banner.copy");

test("going from one screen to the other never loses the place", async ({ browser }) => {
  test.slow();
  const { claire, copy, token } = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const sales = { labels: { fr: "Ventes" }, descriptions: {} };
  await inCopy("POST", "/schemas/modules", { key: "sales", needs: ["base"], ...sales });
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "deal",
    labels: { fr: "Opportunité" },
    plurals: { fr: "Opportunités" },
  });
  await inCopy("POST", "/environments/batch/close", { name: "Ventes" });
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, token);

  // Nothing has to be opened before the settings change.
  const roles = `${recette}/reglages/roles`;
  await page.goto(roles);
  await expect(page.getByRole("link", { name: "Créer un rôle" })).toBeVisible(SLOW);
  await expect(band(page)).toHaveText("Copie « Recette » · aucun changement depuis la v2");
  const own = { name: "Assistant", permissions: [] };
  const assistant = await inCopy<{ id: string }>("POST", "/roles", own);
  await page.reload();
  await expect(band(page)).toContainText("Copie « Recette » · 1 changement depuis la v2", SLOW);
  await expect(band(page).getByRole("button", { name: "Enregistrer une version…" })).toBeVisible();
  // Undone by hand, there is nothing to save any more.
  await page.getByRole("link", { name: "Assistant" }).click();
  await expect(page).toHaveURL(`${roles}/${assistant.id}`);
  await page.getByRole("button", { name: "Supprimer le rôle…" }).click();
  await page.getByRole("button", { name: "Supprimer le rôle", exact: true }).click();
  await expect(band(page)).toContainText("aucun changement depuis la v2");
  await expect(band(page).getByRole("button", { name: "Enregistrer une version…" })).toHaveCount(0);
  await inCopy("POST", "/roles", own);

  // The page of the records of an own object is with the pages of its module. None is needed.
  const module = `${recette}/objets/nos-modules/sales`;
  await page.goto(module);
  await its(page).getByRole("link", { name: "Fiche « Opportunité »" }).click(SLOW);
  await expect(page).toHaveURL(/\/personnaliser\/m_sales/);
  // Saving is beside what ends the changes, on its right.
  const saves = band(page).locator("[data-saves]");
  // It comes with the page, and moves the other one.
  await expect(async () => {
    const ends = (await band(page).getByRole("button", { name: "Enregistrer une version…" }).boundingBox())!;
    const at = (await saves.boundingBox())!;
    expect(at.x).toBeGreaterThan(ends.x + ends.width);
    expect(at.x + at.width).toBeGreaterThan(page.viewportSize()!.width - 60);
    expect(Math.abs(at.y - ends.y)).toBeLessThan(6);
  }).toPass(SLOW);
  await expect(page.getByRole("button", { name: "Régler « Section sans nom »" }).first()).toBeVisible(
    SLOW,
  );
  await expect(its(page).getByRole("link", { name: "Fiche « Opportunité »" })).toBeVisible();
  const composed = page.url();

  // Each step of a widget is one step back.
  await page.getByRole("button", { name: "Régler « Section sans nom »" }).first().click();
  await addIn(page, "Nouveau widget");
  await radio(page, "Chiffre").check(SLOW);
  await button(page, "Continuer").click();
  await expect(radio(page, "Opportunité")).toBeVisible();
  await page.goBack();
  await expect(radio(page, "Chiffre")).toBeChecked();
  await button(page, "Continuer").click();
  await button(page, "Retour").click();
  await expect(radio(page, "Chiffre")).toBeChecked();
  await button(page, "Continuer").click();
  await radio(page, "Opportunité").check();
  await button(page, "Continuer").click();
  await nameIt(page, "Total", "Total");
  // What is typed is not lost without a word.
  await page.goBack();
  const leaving = page.getByRole("dialog", { name: "Quitter sans enregistrer ?" });
  await expect(leaving.getByRole("button")).toHaveText([
    "Continuer la saisie",
    "Quitter sans enregistrer",
  ]);
  await leaving.getByRole("button", { name: "Continuer la saisie" }).click();
  // Neither by ending the changes.
  await band(page).getByRole("button", { name: "Enregistrer une version…" }).click();
  await expect(page.getByRole("dialog")).toContainText("Enregistrez ou annulez d'abord");
  await page.getByRole("button", { name: "Continuer la saisie" }).click();
  await expect(gridOf(page).getByLabel("Nom", { exact: true })).toHaveValue("Total");
  // On the way, a guard: the steps are still there.
  await gridOf(page).getByRole("button", { name: "Nouveau guard" }).click();
  await expect(page).toHaveURL(/guards\/nouveau/);
  await gridOf(page).getByRole("link", { name: "Annuler" }).click();
  await expect(gridOf(page).getByLabel("Nom", { exact: true })).toHaveValue("Total");
  await gridOf(page).getByLabel("Valeur", { exact: true }).selectOption("Nombre de fiches");
  await button(page, "Créer et revenir à la fiche").click();
  await expect(page).toHaveURL(composed);
  await expect(page.locator(".arrange-widget", { hasText: "Total" })).toBeVisible(SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const saving = page.getByRole("button", { name: "Enregistrer", exact: true });
  await expect(saving).toHaveCount(0, SLOW);

  // Its steps are over: nothing leads back to them.
  await page.goBack();
  await expect(page).not.toHaveURL(/widgets\/nouveau/);

  // « Annuler » leads back to where a guard was asked for: the module, or the list of them all.
  const company = page.getByRole("navigation", { name: "Guards", exact: true });
  await page.goto(module);
  await company.getByRole("link", { name: "Nouveau guard" }).click(SLOW);
  // About the object of the module.
  const about = (label: string) =>
    gridOf(page).getByLabel(label, { exact: true }).locator("option:checked");
  await expect(about("Porte sur")).toHaveText("Opportunité", SLOW);
  await gridOf(page).getByRole("link", { name: "Annuler" }).click();
  await expect(page).toHaveURL(module);
  await page.goto(`${recette}/objets/guards`);
  await page.locator(".guards-center").getByRole("link", { name: "Nouveau guard" }).first().click(SLOW);
  await gridOf(page).getByRole("link", { name: "Annuler" }).click(SLOW);
  await expect(page).toHaveURL(`${recette}/objets/guards`);
  // The same for a norm, that is made beside an object.
  await page.goto(module);
  await page.getByRole("link", { name: "Nouvelle norme" }).click(SLOW);
  await button(page, "Annuler").click(SLOW);
  await expect(page).toHaveURL(module);
  // A workflow is about the object of the module too.
  await page.goto(module);
  await page.getByRole("link", { name: "Nouveau workflow" }).click(SLOW);
  await expect(about("Porte sur")).toHaveText("Opportunité", SLOW);

  // From a page as it is seen, and back, even after a reload.
  await inCopy("POST", "/widgets/pages/sales", {
    key: "day",
    labels: { fr: "Ma journée" },
    kind: "widgets",
    in_menu: true,
  });
  const seen = `${recette}/pages/sales/day`;
  await page.goto(seen);
  await page.getByRole("link", { name: "Composer la page" }).click(SLOW);
  await expect(page).toHaveURL(/nos-modules\/sales\/pages\/day/);
  await page.reload();
  await page.locator(".arrange-bar").getByRole("link", { name: "Annuler" }).click(SLOW);
  await expect(page).toHaveURL(seen);

  // Each change leads to what changed.
  const { id: deals } = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_sales.deal");
  const field = (key: string, name: string, more: object) =>
    inCopy("POST", `/schemas/${deals}/fields`, { key, labels: { fr: name }, multiple: false, ...more });
  await field("amount", "Montant", { type: "number" });
  await field("origin", "Origine", {
    type: "list",
    new_list: { labels: { fr: "Origines" }, tree: false },
  });
  await inCopy("POST", "/roles", { name: "Vendeur", permissions: [] });
  await inCopy("POST", "/guards", {
    labels: { fr: "Nommée" },
    object: "m_sales:deal",
    definition: { matching: "all", conditions: [{ type: "field", field: "name", is: "filled" }] },
  });
  await page.goto(module);
  await band(page).getByRole("link", { name: "Voir les changements" }).click(SLOW);
  const changes = page.url();
  for (const [change, where] of [
    ["Propriété : Montant", /tables\/m_sales\.deal\/champs\//],
    ["Liste de valeurs : Origines", /tables\/origins|tables\/origines/],
    ["Rôle : Vendeur", /reglages\/roles\/[0-9a-f-]{36}$/],
    ["Guard : Nommée", /objets\/guards\/[0-9a-f-]{36}$/],
    ["Page : Ma journée", /pages\/day$/],
    ["Widget : Total", /objets\/widgets\/[0-9a-f-]{36}$/],
  ] as const) {
    await page.goto(changes);
    await page.getByRole("link", { name: change, exact: true }).click(SLOW);
    await expect(page).toHaveURL(where);
    await expect(page.getByText(change.split(" : ")[1]!).first()).toBeVisible(SLOW);
  }

  // The version is saved without leaving the page either.
  await page.goto(module);
  await band(page).getByRole("button", { name: "Enregistrer une version…" }).click(SLOW);
  await page.getByLabel("Qu'avez-vous changé ?").fill("Total");
  await page.getByRole("button", { name: "Enregistrer la v3" }).click();
  await expect(band(page)).toContainText("La version 3 est enregistrée.");
  await expect(page).toHaveURL(module);
  await page.close();
});
