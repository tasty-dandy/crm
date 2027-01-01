/** The button of a widget that makes a record, linked to the one of the screen. */
import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3161";
const HOME = `http://${ADDRESS}`;
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("widget_adds", ADDRESS, {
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
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });

test("a ticket is made from the page of its account", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const recette = `${HOME}/${copy.slug}`;

  const quai = await inCopy<{ id: string }>("POST", "/accounts", {
    name: "Brasserie du Quai",
    status: "customer",
  });

  // « Tickets », whose records lead to an account, with a table of them.
  await inCopy("POST", "/environments/batch");
  const module = { key: "support", labels: { fr: "Tickets" }, descriptions: {}, needs: ["base"] };
  await inCopy("POST", "/schemas/modules", module);
  await inCopy("POST", "/schemas/modules/support/objects", {
    key: "ticket",
    labels: { fr: "Ticket" },
    plurals: { fr: "Tickets" },
  });
  const schema = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_support.ticket");
  await inCopy("POST", `/schemas/${schema.id}/fields`, {
    key: "account",
    labels: { fr: "Compte" },
    type: "link",
    target: "accounts",
    multiple: false,
  });
  await inCopy("POST", "/widgets", {
    key: "tickets",
    labels: { fr: "Tickets du compte" },
    component: "table",
    object: "m_support:ticket",
    definition: {
      places: { columns: [{ type: "information", key: "name" }] },
      opens: true,
    },
  });
  const { version } = await inCopy<{ version: string | null }>(
    "GET",
    "/widgets/screens/account/layout",
  );
  const content = [
    { type: "widget", key: "tickets", widget: "tickets", path: ["m_support:ticket.account"] },
  ];
  await inCopy("PUT", "/widgets/screens/account/layout", {
    version,
    sections: [{ key: "top", width: "full", arrangement: "top", content }],
  });

  // The button is a setting of the widget, with its own words.
  const page = await pageOf(browser, all.token);
  await page.goto(`${recette}/objets/nos-modules/support`);
  const widgets = await opened(page, "Widgets");
  await widgets.getByRole("link", { name: "Tickets du compte" }).click(SLOW);
  await expect(gridOf(page).getByRole("heading", { name: "Tickets du compte" })).toBeVisible(SLOW);
  await expect(typed(page, "Texte du bouton")).toHaveCount(0);
  await gridOf(page).getByLabel("Bouton d'ajout").selectOption("Oui");
  const save = gridOf(page).getByRole("button", { name: "Enregistrer", exact: true });
  await save.click();
  await expect(gridOf(page).getByText("Écrivez ce texte.")).toBeVisible();
  await typed(page, "Texte du bouton").fill("Nouveau ticket");
  await expect(page.locator(".building .widget").getByText("Nouveau ticket")).toBeVisible(SLOW);
  await save.click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  const lea = await member(all, "Léa", ["accounts.read", "m_support:ticket.read"]);
  await inCopy("POST", "/environments/batch/close", { name: "Tickets" });

  // From the account, its ticket is linked to it. Then it is there.
  const account = `${recette}/comptes/${quai.id}`;
  await page.goto(account);
  const widget = page.locator(".widget", { hasText: "Tickets du compte" });
  await expect(widget).toContainText("Rien à afficher.", SLOW);
  await widget.getByRole("link", { name: "Nouveau ticket" }).click();
  await expect(page.getByText("Brasserie du Quai")).toBeVisible(SLOW);
  await page.getByLabel("Nom", { exact: true }).fill("Tireuse en panne");
  await page.getByRole("button", { name: "Créer la fiche" }).click();
  await expect(page).toHaveURL(account, SLOW);
  await expect(widget.getByRole("link", { name: "Tireuse en panne" })).toBeVisible(SLOW);

  // Whoever gives up is back there too.
  await widget.getByRole("link", { name: "Nouveau ticket" }).click();
  await page.getByRole("link", { name: "Annuler" }).click(SLOW);
  await expect(page).toHaveURL(account, SLOW);

  // Someone who only looks at tickets has no button.
  const reader = await pageOf(browser, lea);
  await reader.goto(account);
  const seen = reader.locator(".widget", { hasText: "Tickets du compte" });
  await expect(seen).toContainText("Tireuse en panne", SLOW);
  await expect(seen.getByText("Nouveau ticket")).toHaveCount(0);
});
