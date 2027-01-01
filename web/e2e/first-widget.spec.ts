import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3132";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("first_widget", ADDRESS, {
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

test("the first widget of a module is made from its page", async ({ browser }) => {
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
  const page = await pageOf(browser, all.token);
  await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales/nouvelle-page`);
  await shows(page, "Nouvelle page");
  await nameIt(page, "Suivi", "Follow-up");
  await button(page, "Créer la page").click();
  await expect(page.getByText(EMPTY)).toBeVisible(SLOW);

  // Nobody made one yet: only the list of the records is there.
  await page.locator(".arrange-add").click();
  await button(page, "Widget").click();
  await shows(page, "Ajouter un widget");
  await expect(gridOf(page).locator(".arrange-cards button")).toHaveCount(1);
  await expect(
    gridOf(page).getByRole("button", { name: /^La liste « Opportunités »/ }),
  ).toBeVisible();
  await button(page, "Nouveau widget").click();
  await expect(page.getByRole("radio", { name: "Chiffre", exact: true })).toBeVisible(SLOW);
  // Whoever builds it stays in the module of the page.
  const module = page.getByLabel("Module", { exact: true });
  await expect(module.locator("option:checked")).toHaveText("Ventes");
  await expect(page.getByRole("link", { name: "Suivi", exact: true }).first()).toBeVisible();

  // Its column, then the direction in which it goes.
  await page.getByRole("radio", { name: "Tableau", exact: true }).click();
  await button(page, "Continuer").click();
  await gridOf(page).getByRole("radio", { name: "Opportunité", exact: true }).check();
  await button(page, "Continuer").click();
  const sort = gridOf(page).getByLabel("Tri", { exact: true });
  await expect(gridOf(page).getByText("Par « Nom ».", { exact: false })).toBeVisible(SLOW);
  await sort.selectOption("Responsable");
  const direction = gridOf(page).getByLabel("Sens", { exact: true });
  await expect(direction.locator("option")).toHaveText(["De A à Z", "De Z à A"]);
  await direction.selectOption("De Z à A");
  await sort.selectOption("Ajouté le");
  await expect(direction.locator("option:checked")).toHaveText("Du plus ancien au plus récent");
  await page.screenshot({ path: "test-results/widget-sort.png" });
  await sort.selectOption("Ordre habituel");
  await expect(direction).toHaveCount(0);
});
