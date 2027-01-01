import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { postal, type Site, sms, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3153";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

test.use({ viewport: { width: 1600, height: 1100 }, deviceScaleFactor: process.env["SHOTS"] ? 2 : 1, actionTimeout: 20_000 });
// They share it, and its company.
test.describe.configure({ mode: "serial" });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;
let all: Awaited<ReturnType<typeof norelia>>;
let recette: string;
/** He only sees the accounts. */
let reader: string;

const { norelia, member, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });
const constant = (value: unknown) => ({ mode: "constant", value });
const add = <T>(path: string, body?: unknown, method = "POST") =>
  all.claire<T>(all.copy.id, method, path, body);
const AUTOMATIONS = "/workflows/module-automations/support";

const ticket = (key: string, name: string, more = {}) => ({
  key,
  service: "crm:create_record",
  context: { object: "m_support:ticket" },
  values: { name: constant(name) },
  ...more,
});
const starts = (key: string, automation: string) => ({
  key,
  service: "crm:start_automation",
  context: { automation: `m_support.automation:${automation}` },
  values: { record: { mode: "link", source: "record" } },
});
const automation = (key: string, name: string, event: string | null, guard: string | null, boxes: unknown[]) => ({
  key,
  labels: labels(name),
  object: "account",
  definition: { starts: event ? [{ event, guard }] : [], boxes },
});

test.beforeAll(async () => {
  test.setTimeout(240_000);
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("automation_runs", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
  all = await norelia();
  recette = `${HOME}/${all.copy.slug}`;
  await postal(all);
  // The settings are open since then.
  reader = await member(all, "Paul", ["accounts.read"]);
  const service = await add<{ id: string }>("/services", sms(`${site.state.url}/sms`));
  await add(`/services/${service.id}/live`, { live: true }, "PUT");
  const needs = ["base", "postal"];
  await add("/schemas/modules", { key: "support", labels: labels("Support"), descriptions: {}, needs });
  await add("/schemas/modules/support/objects", {
    key: "ticket",
    labels: labels("Ticket"),
    plurals: labels("Tickets"),
  });
  await add("/schemas/tables/m_support.ticket", undefined, "PUT");
  for (const status of ["customer", "prospect"]) {
    await add("/guards", {
      key: status,
      labels: labels(status === "customer" ? "C'est un compte client" : "C'est un prospect"),
      object: "account",
      definition: { matching: "all", conditions: [{ type: "field", field: "status", is: "is", value: status }] },
    });
  }
});

test.afterAll(() => {
  stop();
  git.stop();
  site.stop();
});

const gridOf = (page: Page) => page.locator(".pg");
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const card = (page: Page) => page.getByRole("region", { name: "Automatismes", exact: true });
const rows = (page: Page, name: string) =>
  page.getByRole("list", { name: new RegExp(`^Ce qu'a fait «\\s${name}\\s»$`) }).getByRole("listitem");
/** A picture for whoever reads the screens, when a folder is given. */
const picture = async (page: Page, name: string, only?: ReturnType<typeof card>) => {
  const folder = process.env["SHOTS"];
  if (folder) await (only ?? page).screenshot({ path: `${folder}/${name}.png` });
};
const account = async (name: string, status: string) =>
  (await add<{ id: string }>("/accounts", { name, status, extended: {} })).id;

/** Adds a box after the last one. */
async function addBox(page: Page, service: string) {
  await page.getByRole("button", { name: "Ajouter une case" }).click();
  await gridOf(page).getByRole("button", { name: new RegExp(`^${service}`) }).click();
}

test("a box waits, and another one starts an automation", async ({ browser }) => {
  test.setTimeout(180_000);
  await add(AUTOMATIONS, automation("follow", "Suivre le client", null, null, [ticket("ticket", "Rappeler")]));
  const message = {
    key: "message",
    service: "m_postal:send_sms",
    context: {},
    values: { number: constant("0601020304"), message: constant("Bienvenue") },
  };
  const first = ticket("ticket", "Appeler le client", { succeeded: { to: "message" } });
  const welcome = automation("welcome", "Accueillir un nouveau client", "account.created", "customer", [first, message]);
  const { id } = await add<{ id: string }>(AUTOMATIONS, welcome);

  const page = await pageOf(browser, all.token);
  await page.goto(`${recette}/objets/automatismes/${id}`);
  await expect(page.getByRole("button", { name: "Ajouter une case" })).toBeVisible(SLOW);
  await expect(page.getByText("ne lance pas encore")).toHaveCount(0);
  await addBox(page, "Attendre");
  const field = (name: string) => gridOf(page).getByRole("group", { name, exact: true });
  await expect(field("Durée").getByLabel("Valeur", { exact: true })).toHaveValue("1");
  await field("Unité").getByLabel("Valeur", { exact: true }).selectOption("minutes");
  await expect(page.locator(".chart-box", { hasText: "Attendre" })).toContainText("1 minute");
  // Back to the message, that did not leave.
  await typed(page, "Réussi").selectOption("2. Envoyer un SMS");
  await typed(page, "Combien de fois au plus").fill("3");
  await typed(page, "Après 3 fois").selectOption("Fin");
  await picture(page, "reglage-attendre");

  await addBox(page, "Lancer un automatisme");
  const choice = typed(page, "Automatisme");
  await choice.selectOption("Suivre le client");
  const record = field("Compte");
  await expect(record.getByLabel("Fiche", { exact: true })).toHaveValue("record");
  await expect(page.locator(".chart-box", { hasText: "Lancer un automatisme" })).toContainText("Suivre le client");
  await picture(page, "reglage-lancer");

  // It comes after the message, and the wait after its error.
  await page.locator(".chart-box", { hasText: "Envoyer un SMS" }).click();
  await typed(page, "En erreur").selectOption("3. Attendre");
  await typed(page, "Réussi").selectOption("4. Lancer un automatisme");
  await page.locator(".chart-box", { hasText: "Attendre" }).click();
  await typed(page, "En erreur").selectOption({ index: 0 });
  await gridOf(page).getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  // For the next ones: two that start each other, on a prospect.
  await add(AUTOMATIONS, automation("second", "Second", null, null, [ticket("ticket", "Tour")]));
  await add(AUTOMATIONS, automation("first", "Premier", "account.created", "prospect", [starts("next", "second")]));
  const second = automation("second", "Second", null, null, [starts("next", "first")]);
  const { labels: name, definition } = second;
  await add(`${AUTOMATIONS}/second`, { version: 1, labels: name, definition, places: {} }, "PUT");
  await add("/environments/batch/close", { name: "Support" });
  await page.close();
});

test("the page of a record tells all that they did", async ({ browser }) => {
  test.setTimeout(240_000);
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  site.state.mood = "broken";
  const port = await account("Brasserie du Port", "customer");
  await page.goto(`${recette}/comptes/${port}`);
  const passages = rows(page, "Accueillir un nouveau client");
  await expect(passages.nth(3)).toContainText("En attente", SLOW);
  await expect(passages.nth(3)).toContainText(/Reprendra\s: /);
  await expect(passages.nth(0)).toContainText("Par Claire Morvan");
  await expect(passages.nth(2)).toContainText("En erreur");
  await picture(page, "fiche-en-attente");
  site.state.mood = "well";

  // Someone who cannot see the tickets does not know the name of the one that was made.
  const paul = await pageOf(browser, reader);
  await paul.goto(`${recette}/comptes/${port}`);
  await expect(rows(paul, "Accueillir un nouveau client").nth(1)).toContainText("Ticket", SLOW);
  await expect(card(paul).getByRole("link")).toHaveCount(0);
  await expect(card(paul)).not.toContainText("Appeler le client");
  await expect(card(paul).getByRole("button", { name: /^Arrêter/ })).toHaveCount(0);
  await paul.close();

  // A minute later, by itself.
  await expect(passages.nth(4)).toContainText("Envoyer un SMS, 2e fois", { timeout: 100_000 });
  await expect(passages.nth(4)).toContainText("Réussi", SLOW);
  await expect(passages.nth(5)).toContainText(/A lancé «\sSuivre le client\s»/, SLOW);
  const link = passages.nth(1).getByRole("link");
  await expect(link).toHaveText(/Ticket\s: Appeler le client/);
  await expect(card(page).locator("summary", { hasText: "Suivre le client" })).toContainText("Terminé", SLOW);
  // Nothing closed what was being read.
  await expect(passages.first()).toBeVisible();
  await picture(page, "fiche-erreur-puis-reussi", card(page));
  await expect(page.locator(".timeline")).toContainText(/a terminé l'automatisme «\sAccueillir un nouveau client\s»/);
  await link.click();
  await expect(page.locator(".timeline")).toContainText(
    /a créé cette fiche depuis l'automatisme «\sAccueillir un nouveau client\s»/,
    SLOW,
  );
  expect(failures).toEqual([]);
  await page.close();
});

test("a loop is explained, and an administrator stops one", async ({ browser }) => {
  test.setTimeout(180_000);
  const page = await pageOf(browser, all.token);
  const lune = await account("Brasserie de la Lune", "prospect");
  await page.goto(`${recette}/comptes/${lune}`);
  await expect(card(page)).toContainText(/L'automatisme «\sPremier\s» et «\sSecond\s» se relancent entre eux sans fin/, SLOW);
  await expect(card(page)).toContainText("Arrêté par une erreur");
  await picture(page, "fiche-boucle", card(page));

  site.state.mood = "broken";
  const phare = await account("Brasserie du Phare", "customer");
  await page.goto(`${recette}/comptes/${phare}`);
  const passages = rows(page, "Accueillir un nouveau client");
  await expect(passages.nth(3)).toContainText("En attente", SLOW);
  await card(page).getByRole("button", { name: /^Arrêter/ }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Ce qui est déjà fait reste fait.");
  await picture(page, "arreter");
  await dialog.getByRole("button", { name: "Arrêter", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(card(page)).toContainText("Un administrateur l'a arrêté.", SLOW);
  await expect(card(page).getByRole("button", { name: /^Arrêter/ })).toHaveCount(0);
  await expect(page.locator(".timeline")).toContainText(/a arrêté l'automatisme/, SLOW);
  await picture(page, "fiche-arret", card(page));
  // Narrow, nothing is cut.
  await page.setViewportSize({ width: 390, height: 900 });
  const wide = await card(page).evaluate((one) => one.scrollWidth > one.clientWidth);
  expect(wide).toBe(false);
  await picture(page, "fiche-arret-etroit", card(page));
  await page.close();
});
