import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3127";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("linked_reference", ADDRESS, {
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

test("a record brings its lines with it", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", { key: "shop", labels: { fr: "Boutique" }, descriptions: {}, needs: [] });
  await inCopy("POST", "/schemas/modules/shop/objects", {
    key: "offer",
    labels: { fr: "Offre" },
    plurals: { fr: "Offres" },
  });
  await inCopy("POST", "/schemas/modules/shop/linked_tables", {
    object: "m_shop.offer",
    key: "steps",
    labels: { fr: "Étapes" },
  });
  const { id } = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_shop.offer__steps");
  await inCopy("POST", `/schemas/${id}/fields`, { key: "title", labels: { fr: "Intitulé" }, type: "text", required: true, multiple: false });
  const page = await pageOf(browser, all.token);
  await page.goto(`${HOME}/${copy.slug}/objets/m_shop%3Aoffer/donnees`);
  await page.getByRole("link", { name: "＋ Ajouter une donnée" }).click(SLOW);
  await shows(page, "Ajouter une donnée");
  await typed(page, "Nom").fill("Audit");
  await button(page, "Ajouter une ligne à « Étapes »").click();
  await button(page, "Ajouter une ligne à « Étapes »").click();
  await gridOf(page).getByLabel("Intitulé").first().fill("Visite");
  await button(page, "Ajouter").last().click();
  await expect(gridOf(page).getByLabel("Intitulé").last()).toHaveAttribute("aria-invalid", "true");
  await gridOf(page).getByLabel("Intitulé").last().fill("Rapport");
  await button(page, "Ajouter").last().click();
  await shows(page, "Audit");
  await expect(page.locator("tbody tr", { hasText: "Audit" })).toContainText("2 lignes");
  await button(page, "Retirer la ligne « Visite »").click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await expect(page.locator("tbody tr", { hasText: "Audit" })).toContainText("1 ligne");
  await page.close();
});
