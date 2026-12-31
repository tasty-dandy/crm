import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3122";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("own_objects_phone", ADDRESS, {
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

test("an object is made and used by keyboard, on a phone, then goes to production", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, production, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  await claire(copy.id, "POST", "/schemas/modules", {
    key: "sales",
    labels: { fr: "Ventes" },
    descriptions: {},
    needs: ["base"],
  });
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  await page.setViewportSize({ width: 390, height: 844 });
  const fits = () =>
    expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth - innerWidth))
      .toBeLessThanOrEqual(0);

  await page.goto(`${recette}/objets/nos-modules/sales/nouvel-objet`);
  await shows(page, "Nouvel objet");
  await typed(page, "Nom").focus();
  await page.keyboard.type("Opportunité");
  await page.keyboard.press("Tab");
  await expect(typed(page, "Au pluriel")).toBeFocused();
  await page.keyboard.type("Opportunités");
  await page.keyboard.press("Tab");
  await expect(typed(page, "Nom en anglais")).toBeFocused();
  await page.keyboard.type("Opportunity");
  await fits();
  await button(page, "Créer l'objet").focus();
  await page.keyboard.press("Enter");
  await shows(page, "Opportunités");
  await fits();

  // With the base module ticked, its lists are offered.
  await button(page, "Ajouter un champ").click();
  await typed(page, "Type").selectOption("Liste de valeurs");
  await expect(
    typed(page, "Liste").getByRole("option", { name: "Secteurs d'activité" }),
  ).toHaveCount(1);
  await page.close();
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Opportunités" });

  const wide = await pageOf(browser, all.token);
  await wide.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(wide.getByText(/^Objet\s: /).first()).toBeVisible(SLOW);
  await wide.getByRole("button", { name: "Mettre en production", exact: true }).click();
  await expect(wide.getByRole("button", { name: "Mettre en production", exact: true })).toHaveCount(
    0,
    { timeout: 60_000 },
  );
  await wide.close();

  // Empty in production, and usable at once.
  const phone = await pageOf(browser, all.token);
  await phone.setViewportSize({ width: 390, height: 844 });
  await phone.goto(`${HOME}/${production.slug}/fiches/sales/opportunity`);
  await phone.getByRole("link", { name: "Nouvelle fiche", exact: true }).first().click();
  await phone.getByLabel("Nom", { exact: true }).fill("Refonte du site");
  await phone.keyboard.press("Enter");
  await expect(phone.getByRole("heading", { name: "Refonte du site", exact: true })).toBeVisible();
  await phone.goto(`${HOME}/${production.slug}/fiches/sales/opportunity`);
  await expect(phone.getByRole("rowheader")).toHaveText(/Refonte du site/);
  await expect
    .poll(() => phone.evaluate(() => document.documentElement.scrollWidth - innerWidth))
    .toBeLessThanOrEqual(0);
  await phone.close();
});
