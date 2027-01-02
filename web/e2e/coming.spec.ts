import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { postal, type Site, sms, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3154";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

test.use({ deviceScaleFactor: process.env["SHOTS"] ? 2 : 1, actionTimeout: 20_000 });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;

test.beforeAll(async () => {
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("coming", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  site.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });
const constant = (value: unknown) => ({ mode: "constant", value });
/** So many days from now, where the company is. */
const day = (days: number) =>
  new Intl.DateTimeFormat("sv-SE", { timeZone: "Europe/Paris" }).format(Date.now() + days * 86_400_000);
const short = (date: string) => date.split("-").toReversed().join("/");
/** A picture for whoever reads the screens, when a folder is given. */
const picture = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("what will leave by itself is listed, with its reasons", async ({ browser }) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const on = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  await postal(all, site);
  const service = await on<{ id: string }>("POST", "/services", sms());
  await on("PUT", `/services/${service.id}/live`, { live: true });
  const needs = ["base", "postal"];
  await on("POST", "/schemas/modules", { key: "support", labels: labels("Support"), descriptions: {}, needs });
  await on("POST", "/schemas/modules/support/objects", {
    key: "ticket",
    labels: labels("Ticket"),
    plurals: labels("Tickets"),
  });
  const schema = await on<{ id: string }>("PUT", "/schemas/tables/m_support.ticket");
  for (const [key, name] of [["installed_on", "Installation le"], ["next_call", "Prochain appel"]] as const) {
    await on("POST", `/schemas/${schema.id}/fields`, { key, type: "date", labels: labels(name) });
  }
  const object = "m_support:ticket";
  await on("POST", "/guards", {
    key: "named",
    labels: labels("Contact joignable"),
    object,
    definition: { matching: "all", conditions: [{ type: "field", field: "extended.next_call", is: "filled" }] },
  });
  const event = (key: string, name: string) =>
    on("POST", "/schemas/events", { module: "support", key, labels: labels(name) });
  await event("to_prepare", "Installation à préparer");
  await event("to_call", "Contact à rappeler");
  const rule = { object, unit: "day", side: "before", at: "08:00", timezone: null, when_past: "nothing", values: {} };
  const before = { ...rule, field: "extended.installed_on", amount: 3, guard: null };
  await on("POST", "/agenda/events/support.to_prepare/rules", before);
  const sameDay = { ...rule, field: "extended.next_call", amount: 0, guard: "named" };
  await on("POST", "/agenda/events/support.to_call/rules", sameDay);
  const automations = "/workflows/module-automations/support";
  const wait = (amount: number, unit: string) => ({
    key: "pause",
    service: "crm:wait",
    context: {},
    values: { amount: constant(amount), unit: constant(unit) },
  });
  await on("POST", automations, {
    key: "again",
    labels: labels("Relance"),
    object,
    definition: { starts: [{ event: "event.support.to_call" }], boxes: [wait(1, "hours")] },
  });
  const message = {
    key: "message",
    service: "m_postal:send_sms",
    context: {},
    values: { number: constant("0601020304"), message: constant("Bienvenue") },
    failed: { to: "pause" },
  };
  await on("POST", automations, {
    key: "welcome",
    labels: labels("Accueillir un nouveau client"),
    object: "account",
    definition: { starts: [{ event: "account.created" }], boxes: [message, wait(4, "days")] },
  });
  await on("POST", "/environments/batch/close", { name: "Support" });

  const recette = `${HOME}/${all.copy.slug}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(`${recette}/reglages/evenements`);
  await page.getByRole("link", { name: "À venir" }).click();
  await expect(page.getByRole("heading", { name: "Rien n'est prévu" })).toBeVisible(SLOW);
  await expect(page.getByRole("main")).toContainText(/sous «\sCe qui le déclenche\s»/);
  await picture(page, "vide");

  site.state.mood = "broken";
  await on("POST", "/accounts", { name: "Brasserie du Port", status: "customer", extended: {} });
  const ticket = (name: string, extended: object) =>
    on<{ id: string }>("POST", "/records/support/ticket", { name, assigned_user_id: null, extended });
  await ticket("Installer la tireuse", { installed_on: day(4) });
  await ticket("Livrer les fûts", { installed_on: day(9) });
  const halles = await ticket("Hôtel des Halles", { next_call: day(1) });
  const rows = page.getByRole("main").getByRole("listitem").filter({ has: page.locator(".event") });
  await expect(async () => {
    await page.reload();
    await expect(rows).toHaveCount(4, { timeout: 3_000 });
  }).toPass(SLOW);

  // The nearest first, under its day.
  const tomorrow = page.getByRole("region", { name: /^Demain, / });
  await expect(tomorrow.getByRole("listitem")).toHaveCount(2);
  const waiting = rows.filter({ hasText: "Suite de l'automatisme" });
  await expect(waiting).toContainText(/4 jours après l'erreur de «\sEnvoyer un SMS\s»/);
  await expect(rows.last()).toContainText("Livrer les fûts");
  await expect(rows.last()).toContainText("3 jours avant");
  await picture(page, "liste");

  // With the keyboard only.
  const call = tomorrow.getByRole("listitem").filter({ hasText: "Contact à rappeler" });
  await expect(call).toContainText("08:00");
  await expect(call).toContainText("Le jour même");
  const opener = call.getByRole("button", { name: /^Voir le détail/ });
  await call.getByRole("link", { name: "Hôtel des Halles" }).focus();
  await page.keyboard.press("Tab");
  await expect(opener).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(opener).toHaveAttribute("aria-expanded", "true");
  const detail = (row: typeof call, name: string) =>
    row.locator("dt", { hasText: name }).locator("xpath=following-sibling::dd[1]");
  await expect(detail(call, "Prévu parce que")).toHaveText(
    new RegExp(`^«\\sProchain appel\\s» est le ${short(day(1))}$`),
  );
  await expect(detail(call, "Seulement si")).toHaveText(/^«\sContact joignable\s», regardé au moment du départ$/);
  await expect(detail(call, "Heure")).toHaveText("08:00, heure de Paris");
  await expect(detail(call, "Ce que cela lancera")).toHaveText(/^Automatisme «\sRelance\s»$/);
  await picture(page, "ligne-date");
  await page.keyboard.press("Tab");
  const place = detail(call, "Réglé dans").getByRole("link");
  await expect(place).toBeFocused();
  await expect(place).toHaveText(/^Module «\sSupport\s», évènement «\sContact à rappeler\s»$/);
  await page.keyboard.press("Enter");
  await expect(page.locator(".pg").getByRole("heading", { name: /Prochain appel/ })).toBeVisible(SLOW);
  await page.goBack();

  await waiting.getByRole("button", { name: /^Voir le détail/ }).click();
  await expect(detail(waiting, "Ce que cela lancera")).toHaveText("Fin de l'automatisme");
  await expect(detail(waiting, "Réglé dans").getByRole("link")).toHaveAttribute("href", /objets\/automatismes\//);
  await picture(page, "ligne-attente");

  // On a phone, everything is there, one below the other.
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(waiting).toContainText(/Service\s: Attendre/);
  const width = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(width).toBeLessThanOrEqual(390);
  for (const cell of await waiting.locator("dd, .author, .lines").all()) {
    const box = (await cell.boundingBox())!;
    expect(box.width).toBeGreaterThan(100);
    expect(box.x + box.width).toBeLessThanOrEqual(390);
  }
  await picture(page, "telephone");
  await page.setViewportSize({ width: 1280, height: 800 });

  // Only what there is can be asked for.
  const events = page.getByLabel("Évènement", { exact: true });
  await expect(events.getByRole("option")).toHaveText([
    "Tous les évènements",
    "Suite d'un automatisme",
    "Contact à rappeler",
    "Installation à préparer",
  ]);
  await events.selectOption("Installation à préparer");
  await expect(rows).toHaveCount(2);
  await page.getByLabel("Objet", { exact: true }).selectOption("Compte");
  await expect(page.getByRole("heading", { name: "Aucun départ ne correspond" })).toBeVisible();
  await page.getByRole("button", { name: "Enlever les filtres" }).click();
  await expect(rows).toHaveCount(4);

  // Another date: it moves, and leaves once the CRM has it so.
  await on("PUT", `/records/support/ticket/${halles.id}`, {
    version: 1,
    record: { name: "Hôtel des Halles", assigned_user_id: null, extended: { next_call: day(30) } },
  });
  await expect(async () => {
    await page.reload();
    await expect(rows.last()).toContainText("Hôtel des Halles", { timeout: 3_000 });
  }).toPass(SLOW);
  expect(failures).toEqual([]);
  await page.close();
});
