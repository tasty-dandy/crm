import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { postal, type Site, sms, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3152";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

test.use({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: process.env["SHOTS"] ? 2 : 1, actionTimeout: 20_000 });
// They share it, and its company.
test.describe.configure({ mode: "default" });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;
let all: Awaited<ReturnType<typeof norelia>>;
let recette: string;

const { norelia, member, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });

test.beforeAll(async () => {
  test.setTimeout(240_000);
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("automations", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
  all = await norelia();
  recette = `${HOME}/${all.copy.slug}`;
  await postal(all, site);
  const add = <T>(path: string, body: unknown, method = "POST") =>
    all.claire<T>(all.copy.id, method, path, body);
  await add("/services", sms());
  const needs = ["base", "postal"];
  await add("/schemas/modules", { key: "support", labels: labels("Support"), descriptions: {}, needs });
  const ticket = { key: "ticket", labels: labels("Ticket"), plurals: labels("Tickets") };
  await add("/schemas/modules/support/objects", ticket);
  const { id } = await add<{ id: string }>("/schemas/tables/m_support.ticket", undefined, "PUT");
  await add(`/schemas/${id}/fields`, { key: "priority", type: "text", labels: labels("Priorité") });
  const condition = { type: "field", field: "status", is: "is", value: "customer" };
  await add("/guards", {
    key: "client",
    labels: labels("C'est un compte client"),
    object: "account",
    definition: { matching: "all", conditions: [condition] },
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  site.stop();
});

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const chart = (page: Page, name = "Accueillir un nouveau client") =>
  page.getByRole("region", { name: `Schéma de l'automatisme « ${name} »` });
const list = (page: Page) => page.getByRole("list", { name: "Cases" });
/** A picture for whoever reads the screens, when a folder is given. */
const picture = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png` });
};

/** A box that comes after another one. */
async function addBox(page: Page, service: string, after?: string) {
  await page.getByRole("button", { name: "Ajouter une case" }).click();
  if (after) await typed(page, "Vient après").selectOption(after);
  await gridOf(page).getByRole("button", { name: new RegExp(`^${service}`) }).click();
}

/** Gives a field of the box its value. */
async function fill(page: Page, name: string, from: string, value?: string) {
  const field = gridOf(page).getByRole("group", { name, exact: true });
  await field.getByLabel("D'où vient sa valeur").selectOption(from);
  if (value && from === "Valeur fixe") await field.getByLabel("Valeur", { exact: true }).fill(value);
  else if (value) await field.getByLabel(/^(Fiche|Champ à copier)$/).selectOption(value);
}

async function addTicket(page: Page, name: string, after?: string) {
  await addBox(page, "Créer une fiche", after);
  await typed(page, "Objet").selectOption("Ticket");
  await fill(page, "Nom", "Valeur fixe", name);
}

test("a company draws an automation, with a way back", async ({ browser }) => {
  test.setTimeout(240_000);
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  page.on("console", (message) => {
    if (message.type() === "error" && !message.text().includes("status of 4")) failures.push(message.text());
  });

  // A module, a new automation, and what starts it.
  await page.goto(`${recette}/objets/nos-modules/support`);
  const its = await opened(page, "Automatismes");
  await its.getByRole("link", { name: /Nouvel automatisme/ }).click(SLOW);
  // The page of the module has a name to type as well.
  await expect(page.getByRole("heading", { name: "Nouvel automatisme", level: 2 }).first()).toBeVisible(SLOW);
  await typed(page, "Nom").fill("Accueillir un nouveau client");
  await typed(page, "Nom en anglais").fill("Welcome");
  await typed(page, "Porte sur").selectOption("Compte");
  await page.getByRole("button", { name: "Retirer Départ 1" }).click();
  await expect(page.getByText("Sans départ, il ne partira que si un workflow ou un autre automatisme le lance.")).toBeVisible();
  await page.getByRole("button", { name: "Ajouter un départ" }).click();
  await page.getByLabel("Évènement", { exact: true }).selectOption({ value: "account.created" });
  await page.locator(".guard-field select").selectOption("C'est un compte client");

  // The boxes come from the services. One is enough, and needs no chart.
  await addTicket(page, "Appeler le client");
  await expect(list(page).getByRole("button", { name: /^1\. Créer une fiche/ })).toContainText("Ticket « Appeler le client »");
  await expect(page.getByRole("button", { name: "Schéma" })).toHaveCount(0);
  await addBox(page, "Envoyer un SMS");
  await expect(gridOf(page)).toContainText("Service du module Adresses postales");
  await fill(page, "Numéro", "Copiée d'une fiche", "Nom");
  await fill(page, "Message", "Valeur fixe", "Bienvenue");
  // Its error leads nowhere: nobody will react.
  await expect(gridOf(page)).toContainText("Personne ne réagira à cette erreur.");
  await expect(page.getByText(/En cas d'erreur, personne ne réagira\s: 1\. Créer une fiche, 2\. Envoyer un SMS\./)).toBeVisible();
  await addTicket(page, "Prévenir l'administrateur", "1. Créer une fiche : En erreur");
  await addTicket(page, "Vérifier le numéro", "2. Envoyer un SMS : En erreur");
  await expect(chart(page).getByRole("button", { name: "4. Créer une fiche, Ticket « Vérifier le numéro »" })).toHaveAttribute("aria-pressed", "true");

  // Back to a box already done: how many times, and what comes next.
  await expect(typed(page, "Combien de fois au plus")).toHaveCount(0);
  await typed(page, "Réussi").selectOption("2. Envoyer un SMS");
  await expect(typed(page, "Combien de fois au plus")).toBeVisible();
  await button(page, "Créer l'automatisme").click();
  const refusal = page.getByRole("alert");
  await expect(refusal).toContainText("Enregistrement impossible");
  await expect(refusal).toContainText("4. Créer une fiche · Réussi, combien de fois ?À remplir.");
  await expect(chart(page).locator(".chart-label.refused")).toHaveText("Réussi, combien de fois ?");
  await expect(typed(page, "Combien de fois au plus")).toHaveAttribute("aria-invalid", "true");
  await picture(page, "refus-fleche");
  await typed(page, "Combien de fois au plus").fill("3");
  await button(page, "Créer l'automatisme").click();
  await expect(refusal).toContainText("4. Créer une fiche · Réussi, 3 fois au plusÀ remplir.");
  // What would come back again is not proposed.
  const exits = await typed(page, "Après 3 fois").locator("option").allTextContents();
  expect(exits).not.toContain("2. Envoyer un SMS");
  await typed(page, "Après 3 fois").selectOption("Fin");

  // A box that nothing leads to is refused, and shown.
  await addBox(page, "Remplir un champ", "Rien pour l'instant");
  await expect(page.getByText(/5\. Remplir un champ\s: Aucune flèche ne mène à cette case/)).toBeVisible();
  await button(page, "Créer l'automatisme").click();
  await expect(refusal).toContainText("5. Remplir un champ");
  await expect(chart(page).locator(".chart-box.refused")).toContainText("Remplir un champ");
  await picture(page, "refus-case");
  await chart(page).getByRole("button", { name: /^4\. Créer une fiche, / }).click();
  await typed(page, "Après 3 fois").selectOption("5. Remplir un champ");

  // Now that something leads there, it can use the first ticket, that may not have been made.
  await chart(page).getByRole("button", { name: /^5\. Remplir un champ/ }).click();
  await typed(page, "Objet").selectOption("Ticket");
  await typed(page, "Champ à remplir").selectOption("Priorité");
  await fill(page, "Priorité", "Valeur fixe", "Haute");
  await expect(gridOf(page)).not.toContainText("qui peut ne pas avoir eu lieu");
  const record = gridOf(page).getByRole("group", { name: "Ticket", exact: true });
  await record.getByLabel("Fiche", { exact: true }).selectOption("4. Ticket « Vérifier le numéro »");
  await expect(gridOf(page)).not.toContainText("qui peut ne pas avoir eu lieu");
  await record.getByLabel("Fiche", { exact: true }).selectOption("1. Ticket « Appeler le client »");
  await button(page, "Créer l'automatisme").click();
  await expect(gridOf(page).getByText("L'automatisme est créé.")).toBeVisible(SLOW);

  // The message is sent from the first box only: it uses its result without a doubt.
  await chart(page).getByRole("button", { name: /^3\. Créer une fiche/ }).click();
  await fill(page, "Nom", "Copiée d'une fiche", "Nom");
  await expect(gridOf(page)).not.toContainText("qui peut ne pas avoir eu lieu");
  const source = gridOf(page).getByRole("group", { name: "Nom", exact: true }).getByLabel("Champ à copier");
  const made = source.locator("optgroup[label*='Appeler le client'] option").first();
  await source.selectOption({ value: (await made.getAttribute("value"))! });
  await expect(gridOf(page)).toContainText(
    "Se sert du résultat de « 1. Créer une fiche », qui peut ne pas avoir eu lieu.",
  );
  await fill(page, "Nom", "Valeur fixe", "Prévenir l'administrateur");

  // With the keyboard: a box is reached, opened and moved.
  const message = chart(page).getByRole("button", { name: /^2\. Envoyer un SMS, / });
  await message.focus();
  await page.keyboard.press("Enter");
  await expect(gridOf(page).getByRole("heading", { name: "Envoyer un SMS" })).toBeVisible();
  const before = (await message.boundingBox())!;
  await page.keyboard.press("Alt+ArrowUp");
  await expect.poll(async () => (await message.boundingBox())!.y).toBeLessThan(before.y);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  type Saved = { id: string; key: string; version: number; places: Record<string, { x: number; y: number }> };
  const saved = async () => {
    const found = await all.claire<Saved[]>(all.copy.id, "GET", "/workflows/module-automations");
    return found.find(({ key }) => key === "welcome")!;
  };
  const { version, places } = await saved();
  // With the mouse too. Moving is no new version.
  const start = (await message.boundingBox())!;
  await page.mouse.move(start.x + 40, start.y + 20);
  await page.mouse.down();
  await page.mouse.move(start.x + 40, start.y + 60, { steps: 5 });
  await page.mouse.move(start.x + 40, start.y + 80, { steps: 5 });
  await page.mouse.up();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  const moved = await saved();
  expect(moved.version).toBe(version);
  expect(moved.places.box_2).not.toEqual(places.box_2);

  // It is there again, at its place, and says the same as a list.
  await page.reload();
  await expect(message).toBeVisible(SLOW);
  await picture(page, "schema-deplace");
  await chart(page).getByRole("button", { name: "Ranger les cases" }).click();
  await message.click();
  await picture(page, "schema");
  await chart(page).getByRole("button", { name: /^4\. Créer une fiche\. Réussi, 3 fois au plus/ }).first().click();
  await picture(page, "retour");
  await expect(typed(page, "Combien de fois au plus")).toHaveValue("3");
  await page.getByRole("button", { name: "Liste", exact: true }).click();
  await expect(list(page).getByRole("button", { name: "Réussi, 3 fois au plus : 2. Envoyer un SMS. Ensuite : 5. Remplir un champ" })).toHaveAttribute("aria-pressed", "true");
  await expect(list(page)).toContainText("En erreur : 3. Créer une fiche");
  await picture(page, "liste");
  // The same settings from there.
  await list(page).getByRole("button", { name: /^2\. Envoyer un SMS/ }).click();
  await expect(gridOf(page).getByRole("group", { name: "Message", exact: true })).toBeVisible();
  await typed(page, "Réussi").selectOption("3. Créer une fiche");
  await expect(list(page).getByRole("button", { name: "Réussi : 3. Créer une fiche" })).toBeVisible();
  await typed(page, "Réussi").selectOption("Fin");

  // The service that it calls stays, and tells who uses it.
  const { services } = await all.claire<{ services: { id: string }[] }>(all.copy.id, "GET", "/services");
  await page.goto(`${recette}/objets/services/${services[0]!.id}`);
  await button(page, "Supprimer").click(SLOW);
  const link = page.getByRole("dialog").getByRole("link", { name: "Accueillir un nouveau client" });
  await expect(link).toBeVisible(SLOW);
  await link.click();
  await expect(chart(page)).toBeVisible(SLOW);
  expect(failures).toEqual([]);
});

test("an arrow is drawn from a box to another one", async ({ browser }) => {
  const box = (key: string, more = {}) => ({
    key,
    service: "crm:create_record",
    context: { object: "m_support:ticket" },
    values: { name: { mode: "constant", value: key } },
    ...more,
  });
  const made = await all.claire<{ id: string }>(all.copy.id, "POST", "/workflows/module-automations/support", {
    key: "drawn",
    labels: labels("À relier"),
    object: "account",
    definition: { starts: [], boxes: [box("box_1", { succeeded: { to: "box_2" } }), box("box_2")] },
    places: {},
  });
  const page = await pageOf(browser, all.token);
  await page.goto(`${recette}/objets/automatismes/${made.id}`);
  const second = page.getByRole("button", { name: "2. Créer une fiche, Ticket « box_2 »" });
  await second.click(SLOW);
  const dot = page.locator(".chart-out.failed.shown");
  await expect(dot).toHaveCount(1);
  const from = (await dot.boundingBox())!;
  const to = (await page.getByRole("button", { name: "1. Créer une fiche, Ticket « box_1 »" }).boundingBox())!;
  await page.mouse.move(from.x + 7, from.y + 7);
  await page.mouse.down();
  await page.mouse.move(to.x + 160, to.y + 120, { steps: 5 });
  await page.mouse.move(to.x + 120, to.y + 40, { steps: 5 });
  await page.mouse.up();
  // It goes back: the same is asked.
  await expect(typed(page, "En erreur")).toHaveValue("box_1");
  await expect(typed(page, "Combien de fois au plus")).toBeVisible();

  // It is undone, then put back.
  await page.keyboard.press("Control+z");
  await expect(typed(page, "En erreur")).not.toHaveValue("box_1");
  await page.keyboard.press("Control+r");
  await expect(page.locator(".chart")).toBeVisible();
  await second.click(SLOW);
  await expect(typed(page, "En erreur")).toHaveValue("box_1");
});

test("it starts from the button of a contact, for its account", async ({ browser }) => {
  test.setTimeout(120_000);
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  const event = await inCopy<{ schema_id: string }>("POST", "/schemas/events", {
    module: "support",
    key: "call_asked",
    labels: labels("Appel demandé"),
  });
  const day = { key: "wished_date", type: "date", labels: labels("Date souhaitée") };
  await inCopy("POST", `/schemas/${event.schema_id}/fields`, day);
  await inCopy("POST", "/schemas/events", {
    module: "support",
    key: "client_told",
    labels: labels("Client prévenu"),
  });
  const contacts = await inCopy<{ id: string }>("PUT", "/schemas/tables/contacts");
  await inCopy("POST", `/schemas/${contacts.id}/fields`, {
    key: "main_account",
    type: "link",
    target: "accounts",
    labels: labels("Compte principal"),
  });

  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(`${recette}/objets/automatismes/nouveau?module=support`);
  await typed(page, "Nom").fill("Rappeler");
  await typed(page, "Nom en anglais").fill("Call back");
  await typed(page, "Porte sur").selectOption("Compte");
  const starts = page.getByRole("region", { name: "Démarre quand" });
  await starts.getByLabel("Évènement", { exact: true }).selectOption("event.support.call_asked");
  const followed = starts.getByRole("group", { name: "La fiche suivie" });
  await expect(followed).toContainText("rien ne démarre : l'historique dit pourquoi.");
  await followed.getByRole("button", { name: /Envoyé depuis\s: contact/i }).click();
  const link = followed.getByRole("combobox", { name: /Envoyé depuis\s: contact/i });
  await expect(link).toHaveValue("record.extended.main_account");
  await picture(page, "depart-fiche-suivie");

  // Its box says who asked, and when.
  await addTicket(page, "-");
  await fill(page, "Nom", "Texte à composer");
  const name = gridOf(page).getByRole("group", { name: "Nom", exact: true });
  await name.getByRole("textbox", { name: "Texte", exact: true }).fill("Rappeler ");
  const insert = async (what: string) => {
    await name.getByRole("button", { name: "Insérer une information" }).click();
    await name.getByLabel("Information", { exact: true }).selectOption(what);
    await name.getByRole("button", { name: "Insérer", exact: true }).click();
  };
  await insert("origin.contact.fields.last_name");
  await insert("started.support.call_asked.extended.wished_date");
  await picture(page, "case-fiche-d-origine");

  // Another one sends an event of the company.
  await addBox(page, "Déclencher un évènement");
  await typed(page, "Évènement").selectOption("Client prévenu");
  const comes = page.getByRole("region", { name: "Ce que la case déclenche" });
  await expect(comes).toContainText("Rien n'écoute cet évènement pour le moment.", SLOW);
  await expect(gridOf(page)).toContainText("Cet évènement n'a pas d'autre champ.");
  await typed(page, "Évènement").selectOption("Appel demandé");
  // Even before it is saved, this automation starts on that one.
  await expect(comes.getByRole("listitem")).toHaveText(["Automatisme « Rappeler »"], SLOW);
  await expect(gridOf(page)).toContainText("La fiche de l'automatisme est toujours transmise.");
  await fill(page, "Date souhaitée", "Date calculée");
  const drawn = chart(page, "Rappeler").getByRole("button", { name: "2. Déclencher un évènement, Appel demandé" });
  await expect(drawn).toHaveAttribute("aria-pressed", "true");
  await picture(page, "case-evenement");

  // A guard made on the way can be about the event, and nothing typed is lost.
  await button(page, "Voir l'automatisme").click();
  await starts.getByRole("button", { name: "Nouveau guard" }).click();
  // The page that is left has a name too.
  await expect(page.getByRole("heading", { name: "Nouveau guard" }).first()).toBeVisible();
  await page.getByRole("textbox", { name: "Nom", exact: true }).fill("Date connue", SLOW);
  await page.getByRole("textbox", { name: "Nom en anglais" }).fill("Known date");
  await gridOf(page).getByLabel("Porte sur", { exact: true }).selectOption("Appel demandé");
  await page.getByRole("button", { name: "Condition sur : appel demandé" }).click();
  await page.getByLabel("Information", { exact: true }).selectOption("Date souhaitée");
  await page.getByLabel("Comparaison").selectOption("est rempli");
  await page.getByRole("button", { name: "Créer et revenir" }).click();
  await expect(starts.locator(".guard-field select")).toHaveValue(/.+/, SLOW);
  await expect(link).toHaveValue("record.extended.main_account");
  await button(page, "Créer l'automatisme").click();
  await expect(gridOf(page).getByText("L'automatisme est créé.")).toBeVisible(SLOW);
  await page.reload();
  await expect(link).toHaveValue("record.extended.main_account", SLOW);
  type Saved = { key: string; definition: { boxes: unknown[]; starts: object[] } };
  const kept = await inCopy<Saved[]>("GET", "/workflows/module-automations");
  const { starts: saved, boxes } = kept.find(({ key }) => key === "call_back")!.definition;
  expect(saved).toEqual([
    expect.objectContaining({ follows: { contact: "record.extended.main_account" } }),
  ]);
  expect(JSON.stringify(boxes[0])).toContain("origin.contact.fields.last_name");
  expect(boxes[1]).toMatchObject({
    service: "crm:send_event",
    context: { object: "account", event: "m_support.event:support.call_asked" },
    values: { record: { mode: "link", source: "record" } },
  });
  // Its page knows both sides.
  type Known = { own: { key: string; sent_by: object[]; heard_by: object[] }[] };
  const { own } = await inCopy<Known>("GET", "/schemas/events");
  const uses = own.find(({ key }) => key === "support.call_asked")!;
  for (const side of [uses.sent_by, uses.heard_by]) {
    expect(side).toEqual([expect.objectContaining({ object: "automation" })]);
  }
  expect(failures).toEqual([]);
});

test("without the right or while the settings are locked, all of it is read and nothing changes", async ({ browser }) => {
  test.setTimeout(240_000);
  const { claire, copy } = all;
  const kept = await claire<{ id: string; key: string }[]>(copy.id, "GET", "/workflows/module-automations");
  const made = kept.find(({ key }) => key === "welcome");
  const seller = await member(all, "Hugo", ["accounts.read"]);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Automatismes" });
  for (const token of [seller, all.token]) {
    const page = await pageOf(browser, token);
    await page.route("**/api/auth/access/*", async (route) => {
      const response = await route.fetch();
      const locked = token === all.token ? { settings_locked: true } : {};
      await route.fulfill({ response, json: { ...(await response.json()), ...locked } });
    });
    await page.goto(`${recette}/objets/automatismes/${made!.id}`);
    await chart(page).getByRole("button", { name: /^2\. Envoyer un SMS, / }).click(SLOW);
    // What it is given is told, by name.
    const message = gridOf(page).getByRole("group", { name: "Message", exact: true });
    await expect(message).toBeVisible(SLOW);
    await expect(message.getByLabel("Valeur", { exact: true })).toBeDisabled();
    await expect(page.getByRole("button", { name: "Enregistrer", exact: true })).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Ajouter une case" })).toHaveCount(0);
    await expect(page.locator(".chart-out.shown")).toHaveCount(0);
    await expect(gridOf(page).locator("select:enabled, input:enabled")).toHaveCount(0);
    await page.getByRole("button", { name: "Liste", exact: true }).click();
    await expect(list(page).getByRole("listitem").first()).toContainText("1. Créer une fiche");
  }

  // On a phone, the list comes first, and nothing sticks out.
  const phone = await pageOf(browser, all.token);
  await phone.setViewportSize({ width: 390, height: 844 });
  await phone.goto(`${recette}/objets/automatismes/${made!.id}`);
  await expect(list(phone).getByRole("listitem").first()).toContainText("1. Créer une fiche", SLOW);
  await picture(phone, "telephone");
  const wide = await phone.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(wide).toBeLessThanOrEqual(0);
});
