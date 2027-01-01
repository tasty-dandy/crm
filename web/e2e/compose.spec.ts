import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3146";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("compose", ADDRESS, {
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
const EMPTY = "Cette page est vide.";

test("a section is set on the page itself, and a mistake is undone", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const names = { labels: { fr: "Ventes" }, descriptions: {} };
  await inCopy("POST", "/schemas/modules", { key: "sales", needs: [], ...names });
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "deal",
    labels: { fr: "Opportunité" },
    plurals: { fr: "Opportunités" },
  });
  const cultures = { cultures: ["fr-FR", "en-GB"], culture: "fr-FR" };
  await inCopy("PUT", "/tenant/cultures", cultures);
  const page = await pageOf(browser, all.token);
  await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales/nouvelle-page`);
  await shows(page, "Nouvelle page");
  await nameIt(page, "Suivi", "Follow-up");
  await button(page, "Créer la page").click();
  await expect(page.getByText(EMPTY)).toBeVisible(SLOW);
  const frame = page.locator(".arrange-frame");
  const save = page.locator(".arrange-bar").getByRole("button", { name: "Enregistrer" });
  const slot = page.locator(".arrange-slot");
  const width = page.locator(".arrange-tool select");

  // Its name, written in its place.
  await page.locator(".arrange-add").click();
  await frame.getByRole("button", { name: "Régler « Section sans nom »" }).dblclick();
  const name = frame.getByRole("textbox", { name: "Nom" });
  await expect(name).toBeFocused();
  await page.keyboard.type("Oubli");
  await page.keyboard.press("Escape");
  await expect(frame.getByRole("button", { name: "Régler « Section sans nom »" })).toBeVisible();
  await frame.getByRole("button", { name: "Régler « Section sans nom »" }).dblclick();
  await page.keyboard.type("Chiffres");
  await page.keyboard.press("Enter");
  await expect(frame.getByRole("button", { name: "Régler « Chiffres »" })).toBeVisible();

  // Its width, with the pen.
  await frame.getByRole("combobox", { name: "Largeur de « Chiffres »" }).selectOption("Moitié");
  await expect(slot).toHaveClass(/width-half/);

  // Undone one by one, then put back. Ctrl+R does not reload.
  await page.evaluate(() => Object.assign(window, { stayed: true }));
  await page.keyboard.press("Control+z");
  await expect(slot).toHaveClass(/width-full/);
  await page.keyboard.press("Control+z");
  await expect(frame.getByRole("button", { name: "Régler « Section sans nom »" })).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(page.getByText(EMPTY)).toBeVisible();
  await expect(page.locator(".arrange-bar").getByRole("button", { name: "Enregistré" })).toBeVisible();
  for (let n = 0; n < 4; n++) await page.keyboard.press("Control+r");
  await expect(slot).toHaveClass(/width-half/);
  await expect(frame.getByRole("button", { name: "Régler « Chiffres »" })).toBeVisible();
  expect(await page.evaluate(() => "stayed" in window)).toBe(true);

  // A name typed in the grid is a single change.
  await frame.getByRole("button", { name: "Régler « Chiffres »" }).click();
  await gridOf(page).getByLabel("Nom", { exact: true }).press("End");
  await page.keyboard.type(" clés");
  await expect(frame.getByRole("button", { name: "Régler « Chiffres clés »" })).toBeVisible();
  await page.keyboard.press("Control+z");
  await expect(frame.getByRole("button", { name: "Régler « Chiffres »" })).toBeVisible();

  // Going to make a widget, then giving up at each step.
  const start = async () => {
    await frame.getByRole("button", { name: "Ajouter un widget dans « Chiffres »" }).click();
    await button(page, "Nouveau widget").click();
    await page.getByRole("radio", { name: "Chiffre", exact: true }).check(SLOW);
  };
  const next = () => button(page, "Continuer").click();
  const back = page.locator(".building").getByRole("link", { name: "Suivi", exact: true });
  const intact = async () => {
    await expect(slot).toHaveClass(/width-half/, SLOW);
    await expect(page.locator(".arrange-widget")).toHaveCount(0);
  };
  await start();
  await expect(page.getByText("sera ajouté dans « Chiffres ».")).toBeVisible();
  await back.click();
  await intact();
  await start();
  await next();
  // The only object is already chosen.
  await expect(page.getByRole("radio", { name: "Opportunité", exact: true })).toBeChecked();
  await back.click();
  await intact();
  await start();
  await next();
  await next();
  await shows(page, "Nouveau widget");
  await back.click();
  await intact();

  // Made, it is in the section, and what was done before can still be undone.
  await start();
  await next();
  await next();
  await nameIt(page, "Total", "Total deals");
  await gridOf(page).getByLabel("Valeur", { exact: true }).selectOption("Nombre de fiches");
  await expect(page.getByLabel("Module", { exact: true }).locator("option:checked")).toHaveText(
    "Ventes",
  );
  await button(page, "Créer et revenir à la page").click();
  await expect(page.getByText("« Total » est ajouté dans « Chiffres ».")).toBeVisible(SLOW);
  await expect(slot.first()).toHaveClass(/width-half/);
  await page.keyboard.press("Control+z");
  await intact();
  await page.keyboard.press("Control+z");
  await expect(width).toHaveValue("full");
  await page.keyboard.press("Control+r");
  await page.keyboard.press("Control+r");
  await expect(page.locator(".arrange-widget")).toHaveCount(1);

  // One that exists goes there at once.
  await frame.getByRole("button", { name: "Ajouter un widget dans « Chiffres »" }).click();
  await gridOf(page).getByRole("button", { name: /^Total/ }).click();
  await expect(page.locator(".arrange-widget")).toHaveCount(2);

  // Its name in the other language is in the grid.
  await frame.getByRole("button", { name: "Régler « Chiffres »" }).click();
  await gridOf(page).getByLabel("Anglais", { exact: true }).fill("Figures");
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await page.keyboard.press("Control+z");
  await expect(page.locator(".arrange-widget")).toHaveCount(2);

  // Everyone sees it above the section, in their language.
  await page.getByRole("link", { name: "Voir la page" }).click();
  const section = (name: string) => page.getByRole("region", { name, exact: true });
  await expect(section("Chiffres").getByRole("heading", { name: "Chiffres" })).toBeVisible(SLOW);
  await expect(section("Chiffres").locator(".widget")).toHaveCount(2);
  await inCopy("PUT", "/auth/culture", { tenant_id: copy.id, culture: "en-GB" });
  await page.reload();
  await expect(section("Figures").locator(".widget")).toHaveCount(2, SLOW);
});
