import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { opened } from "./families.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3130";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("module_widgets", ADDRESS, {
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
const radio = (page: Page, name: string | RegExp) =>
  gridOf(page).getByRole("radio", { name, ...(typeof name === "string" && { exact: true }) });
const its = (page: Page) => page.getByRole("navigation", { name: "Widgets", exact: true });
const SECTION = "Régler « Section sans nom »";

test("a module brings its widgets, which leave the screens and come back with it", async ({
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
  const applied = () =>
    expect
      .poll(async () => {
        type Shown = { update: { ended_at: string | null; failure: unknown } | null };
        const { update } = await live<Shown>("GET", "/environments");
        return Boolean(update?.ended_at) && update?.failure === null;
      }, SLOW)
      .toBe(true);

  // « Opportunités », whose records lead to an account, and another module that it does not need.
  await inCopy("POST", "/environments/batch");
  for (const [key, name, object] of [
    ["sales", "Opportunités", "deal"],
    ["claims", "Réclamations", "claim"],
  ] as const) {
    const module = { ...named(key, name), descriptions: {}, needs: ["base"] };
    await inCopy("POST", "/schemas/modules", module);
    await inCopy("POST", `/schemas/modules/${key}/objects`, {
      ...named(object, name.slice(0, -1)),
      plurals: { fr: name },
    });
    const target = `m_${key}.${object}`;
    const schema = await inCopy<{ id: string }>("PUT", `/schemas/tables/${target}`);
    await inCopy("POST", `/schemas/${schema.id}/fields`, {
      ...named("account", "Compte"),
      type: "link",
      target: "accounts",
      multiple: false,
    });
  }
  // A copy that is being changed takes no record.
  await inCopy("POST", "/environments/batch/close", { name: "Deux modules" });
  const account = { name: "Brasserie du Quai", status: "customer" };
  const quai = await inCopy<{ id: string }>("POST", "/accounts", account);
  for (const [name, extended] of [
    ["Refonte du site", { account: quai.id }],
    ["Étiquettes", { account: quai.id }],
    ["Ailleurs", {}],
  ] as const) {
    await inCopy("POST", "/records/sales/deal", { name, assigned_user_id: null, extended });
  }

  await inCopy("POST", "/environments/batch");

  // One is made under the objects of the module, and shows what this environment has.
  const page = await pageOf(browser, all.token);
  const module = `${recette}/objets/nos-modules/sales`;
  await page.goto(module);
  await shows(page, "Opportunités");
  await opened(page, "Widgets");
  await expect(its(page).getByText("Un widget montre des données")).toBeVisible();
  await its(page).getByRole("link", { name: "Nouveau widget" }).click();
  await radio(page, "Chiffre").check(SLOW);
  await button(page, "Continuer").click();
  // It is known already.
  await expect(gridOf(page).getByRole("radio")).toHaveCount(1);
  await radio(page, "Opportunité").check();
  await button(page, "Continuer").click();
  await expect(gridOf(page).getByText("Widget du module « Opportunités »")).toBeVisible();
  await nameIt(page, "Montant en cours", "Current amount");
  await expect(gridOf(page).getByText("current_amount", { exact: true })).toBeVisible();
  await typed(page, "Valeur").selectOption("Nombre de fiches");
  await expect(page.locator(".building .arrange-widget")).toContainText("2", SLOW);
  // The guards and the presets are of the whole company: its module stays on the left.
  const onLeft = page.getByRole("combobox", { name: "Module", exact: true }).locator("option:checked");
  await gridOf(page).getByRole("button", { name: "Nouveau guard" }).click();
  await shows(page, "Nouveau guard");
  await expect(onLeft).toHaveText("Opportunités");
  await page.reload();
  await shows(page, "Nouveau guard");
  await expect(onLeft).toHaveText("Opportunités");
  await gridOf(page).getByRole("link", { name: "Annuler" }).click();
  await expect(typed(page, "Nom")).toHaveValue("Montant en cours");
  await expect(onLeft).toHaveText("Opportunités");
  await button(page, "Créer le widget").click();
  await shows(page, "Montant en cours");
  await (await opened(page, "Presets")).getByRole("link", { name: "Nouveau preset" }).click();
  await expect(page.getByRole("heading", { name: "Nouveau preset" })).toBeVisible();
  await expect(onLeft).toHaveText("Opportunités");
  await page.goBack();
  await shows(page, "Montant en cours");
  await expect(gridOf(page).getByText("Il n'est sur aucune fiche.")).toBeVisible();

  // From the screen of an account, it is asked where the new one goes.
  await page.goto(`${recette}/comptes/${quai.id}`);
  await page.getByRole("link", { name: "Personnaliser la fiche" }).click(SLOW);
  await page.getByRole("button", { name: "Section", exact: true }).first().click(SLOW);
  await button(page, "Widget").click();
  await expect(gridOf(page).getByRole("list", { name: "Opportunités" })).toContainText(
    "Montant en cours",
  );
  await button(page, "Nouveau widget").click();
  await radio(page, "Chiffre").check(SLOW);
  await button(page, "Continuer").click();
  await expect(gridOf(page).getByRole("radiogroup", { name: "Module" }).getByRole("radio")).toHaveCount(3);
  await expect(gridOf(page).getByText("Un objet manque ?")).toHaveCount(0);
  await radio(page, "Opportunités").check();
  await radio(page, "Opportunité").check();
  await button(page, "Continuer").click();
  await nameIt(page, "Opportunités en cours", "Open deals");
  await typed(page, "Valeur").selectOption("Nombre de fiches");
  await button(page, "Créer et revenir à la fiche").click();
  await expect(page.getByText("« Opportunités en cours » est ajouté dans")).toBeVisible(SLOW);
  await expect(
    page.locator(".widget", { hasText: "Opportunités en cours" }).first(),
  ).toContainText("2", SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.locator(".arrange-bar")).toHaveCount(0, SLOW);

  // It tells where it is, and does not go while it is there.
  await page.goto(module);
  await opened(page, "Widgets");
  await its(page).getByRole("link", { name: "Opportunités en cours" }).click(SLOW);
  await shows(page, "Opportunités en cours");
  await expect(gridOf(page).getByRole("link", { name: "Fiche d'un compte" })).toBeVisible();
  await button(page, "Supprimer").click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("link", { name: "Fiche d'un compte" })).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Supprimer le widget" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Fermer" }).click();

  // The screen of its object is delivered with it, and only shows what it needs.
  await page.goto(`${recette}/personnaliser/m_sales:deal`);
  await expect(
    gridOf(page).getByText("Sa disposition est livrée avec le module."),
  ).toBeVisible(SLOW);
  await page.getByRole("button", { name: "Section", exact: true }).first().click();
  await button(page, "Widget").click();
  await button(page, "Nouveau widget").click();
  await radio(page, "Chiffre").check(SLOW);
  await button(page, "Continuer").click();
  await expect(radio(page, "Réclamations")).toHaveCount(0);
  await expect(gridOf(page).getByText("Un objet manque ?")).toBeVisible();
  await gridOf(page).getByRole("link", { name: "Choisir les modules nécessaires" }).click();
  await shows(page, "Opportunités");
  await expect(gridOf(page).getByRole("checkbox", { name: /^Réclamations/ })).not.toBeChecked();

  // Before it goes in production, everyone knows what comes and what is left to do.
  await inCopy("POST", "/environments/batch/close", { name: "Opportunités" });
  await page.goto(`${norelie}/reglages/environnements/${copy.id}/production`);
  await expect(
    page.getByText("Le module « Opportunités » arrive avec 2 widgets."),
  ).toBeVisible(SLOW);
  const part = (title: string) => page.locator(".deliveries > li", { hasText: title });
  await expect(part("Déjà placé")).toContainText("Opportunités en cours, sur : Fiche d'un compte");
  await expect(part("À placer")).toContainText("Montant en cours");
  async function puts() {
    await page.getByRole("button", { name: "Mettre en production" }).click();
    await expect(page).toHaveURL(/environnements$/, SLOW);
    await applied();
  }
  await puts();
  const there = await live<{ id: string }>("POST", "/accounts", account);
  await live("POST", "/records/sales/deal", {
    name: "Refonte",
    assigned_user_id: null,
    extended: { account: there.id },
  });
  await page.goto(`${norelie}/comptes/${there.id}`);
  await expect(page.locator(".widget", { hasText: "Opportunités en cours" })).toContainText(
    "1",
    SLOW,
  );

  // What is changed since then is told, and can be given up.
  await inCopy("POST", "/environments/batch");
  await page.goto(module);
  await opened(page, "Widgets");
  await its(page).getByRole("link", { name: "Montant en cours" }).click(SLOW);
  await shows(page, "Montant en cours");
  await expect(page.getByText("Vous avez changé ce widget.")).toHaveCount(0);
  await typed(page, "Nom").fill("Le mien");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const changed = page.locator(".banner", { hasText: "Vous avez changé ce widget." });
  await expect(changed).toContainText("Nom : Montant en cours", SLOW);
  await changed.getByRole("button", { name: "Reprendre la version du module" }).click();
  await shows(page, "Montant en cours");
  await expect(gridOf(page).getByText("Le widget a repris la version du module.")).toBeVisible();
  await expect(changed).toHaveCount(0);

  // Someone who does not make modules only looks at them.
  const lea = await member(all, "Léa", ["accounts.read", "m_sales:deal.read", "schemas.write"]);
  const reader = await pageOf(browser, lea);
  await reader.goto(module);
  await opened(reader, "Widgets");
  await its(reader).getByRole("link", { name: "Montant en cours" }).click(SLOW);
  await shows(reader, "Montant en cours");
  await expect(gridOf(reader).getByText("Lecture seule.")).toBeVisible();
  await expect(reader.getByRole("button", { name: "Enregistrer", exact: true })).toHaveCount(0);
  await expect(its(reader).getByRole("link", { name: "Nouveau widget" })).toHaveCount(0);

  // The module goes: what leaves the screen is told.
  await page.goto(module);
  await shows(page, "Opportunités");
  await button(page, "Supprimer").click();
  await expect(dialog.getByText("Montant en cours et Opportunités en cours")).toBeVisible(SLOW);
  await expect(dialog.getByText("Fiche d'un compte", { exact: true })).toBeVisible();
  await dialog.getByRole("button", { name: "Supprimer" }).click();
  await expect(dialog).toHaveCount(0, SLOW);
  await inCopy("POST", "/environments/batch/close", { name: "Sans les opportunités" });
  await page.goto(`${norelie}/reglages/environnements/${copy.id}/production`);
  await page.getByRole("radio", { name: /Archiver/ }).check(SLOW);
  await puts();
  await page.goto(`${norelie}/comptes/${there.id}`);
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible(SLOW);
  await expect(page.locator(".widget", { hasText: "Opportunités en cours" })).toHaveCount(0);

  // Another one is placed meanwhile: it stays, and the former one is back next to it.
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/widgets", {
    ...named("claims", "Réclamations ouvertes"),
    component: "number",
    object: "m_claims:claim",
    definition: { places: { value: [{ type: "calculation", calculation: "count" }] } },
  });
  await page.goto(`${recette}/comptes/${quai.id}`);
  await page.getByRole("link", { name: "Personnaliser la fiche" }).click(SLOW);
  await page.getByRole("button", { name: SECTION }).first().click(SLOW);
  await button(page, "Widget").click();
  await gridOf(page).getByRole("button", { name: /^Réclamations ouvertes/ }).click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.locator(".arrange-bar")).toHaveCount(0, SLOW);
  await page.goto(`${recette}/objets/archives/sales`);
  await shows(page, "Opportunités");
  await button(page, "Rétablir").click();
  await dialog.getByRole("button", { name: "Rétablir" }).click(SLOW);
  await expect(gridOf(page).getByText("Le module est rétabli.")).toBeVisible(SLOW);
  await page.goto(`${recette}/personnaliser/account`);
  const widgets = page.locator(".widget h2");
  await expect(widgets.filter({ hasText: "Opportunités en cours" })).toHaveCount(1, SLOW);
  await expect(widgets.filter({ hasText: "Réclamations ouvertes" })).toHaveCount(1);
});
