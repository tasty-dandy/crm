/** What a module does with an order that another program sends: from its settings to its records. */
import { createHmac } from "node:crypto";
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3158";
const HOME = `http://${ADDRESS}`;
const SECRET = "un secret que seule la boutique connaît";
const expect = base.configure({ timeout: 15_000 });

const SHOP = `openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
  commande.creee:
    post:
      description: Envoie la commande avec toutes ses lignes.
      requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } }
components:
  schemas:
    Commande:
      type: object
      required: [numero, date]
      properties:
        numero: { type: string }
        date: { type: string, format: date }
        lignes: { type: array, items: { $ref: "#/components/schemas/Ligne" } }
    Ligne:
      type: object
      required: [article]
      properties:
        article: { type: string }
        quantite: { type: number }
`;
const order = (numero: string, lignes: [string, number][]) => ({
  _type: "commande.creee",
  numero,
  date: "2026-12-30",
  lignes: lignes.map(([article, quantite]) => ({ article, quantite })),
});

const ORDER_SCRIPT = `{
  "name": "Commande " + $.event.numero,
  "number": $.event.numero,
  "day": $.event.date
}`;
const LINES_SCRIPT = `[
  {
    "$source": $.event.lignes,
    "article": $.article,
    "quantity": $.quantite
  }
]`;

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const script = (page: Page, rank: number) => page.getByRole("textbox", { name: `Script de l'étape ${rank}` });
async function write(page: Page, rank: number, text: string) {
  await script(page, rank).fill(text);
  await page.keyboard.press("Escape");
}

/** The list takes no answer just after it opens: someone may still be typing. */
async function accept(page: Page) {
  await page.waitForTimeout(150);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
}

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

// Each one installs its company, in turn at the same address.
test.describe("a module saves what another program sends", () => {
  test.describe.configure({ mode: "default" });
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("transactions", ADDRESS, {
      CRM_PUBLIC_URL: HOME,
      CRM_SECRET_KEY: "ab".repeat(32),
      CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    });
  });
  test.afterEach(async () => {
    await stop();
    git.stop();
  });
  const { norelia, member, pageOf } = copiesOn(HOME, () => git);
  type Norelia = Awaited<ReturnType<typeof norelia>>;

  /** Orders with their lines, and a shop that sends some. */
  async function ready({ claire, copy }: Norelia, text = SHOP, exposed = ["commande.creee"], needs: string[] = []): Promise<string> {
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    await ask("POST", "/environments/batch");
    const module = { key: "sales", labels: { fr: "Ventes" }, descriptions: {}, needs };
    await ask("POST", "/schemas/modules", module);
    const made = { key: "order", labels: { fr: "Commande" }, plurals: { fr: "Commandes" } };
    await ask("POST", "/schemas/modules/sales/objects", made);
    const linked = { object: "m_sales.order", key: "lines", labels: { fr: "Lignes" } };
    await ask("POST", "/schemas/modules/sales/linked_tables", linked);
    const fields: [string, string, string, string, object?][] = [
      ["m_sales.order", "number", "Numéro", "text"],
      ["m_sales.order", "day", "Date", "date"],
      ["m_sales.order__lines", "article", "Article", "text"],
      ["m_sales.order__lines", "quantity", "Quantité", "number", { minimum: 1 }],
    ];
    for (const [table, key, name, type, more] of fields) {
      const { id } = await ask<{ id: string }>("PUT", `/schemas/tables/${table}`);
      const field = { key, labels: { fr: name }, type, multiple: false, ...more };
      await ask("POST", `/schemas/${id}/fields`, field);
    }
    const file = { name: "boutique.yaml", text };
    const contract = await ask<{ id: string }>("POST", "/webhooks/contracts", file);
    const proof = {
      kind: "hmac", algorithm: "sha256", signed: "body", separator: ".", encoding: "hex",
      header: "X-Signature", prefix: "", timestamp_header: "X-Timestamp",
    };
    const service = await ask<{ id: string }>("POST", "/webhooks/services", {
      name: "Boutique en ligne",
      personal: {},
      exposed,
      source: { from: "space", contract_id: contract.id },
      reception: { method_source: "field", method_name: "_type", proof },
    });
    await ask("PUT", `/webhooks/services/${service.id}/secret`, { secret: SECRET });
    const { token } = await ask<{ token: string }>("GET", `/webhooks/services/${service.id}/receiver`);
    return `${HOME}/api/incoming/webhooks/${token}`;
  }

  async function send(address: string, message: object) {
    const body = JSON.stringify(message);
    const signature = createHmac("sha256", SECRET).update(body).digest("hex");
    const headers = { "content-type": "application/json", "x-signature": signature };
    expect((await fetch(address, { method: "POST", headers, body })).status).toBe(200);
  }

  test("from the steps to the records", async ({ browser }) => {
    test.slow();
    const all = await norelia();
    const address = await ready(all);
    const { claire, copy, token } = all;
    const page = await pageOf(browser, token);
    const over = () =>
      page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
    const family = page.getByRole("navigation", { name: "Quand un évènement arrive" });
    await family.getByRole("link", { name: "Nouvelle transaction" }).click();
    await page.getByLabel("Évènement reçu").selectOption({ label: "commande.creee" });
    await expect(page.getByText(/Documentation du contrat\s: «\sEnvoie la commande avec toutes ses lignes\.\s»/)).toBeVisible();

    // The first step starts with the first object, and a key has to be chosen.
    const first = page.getByRole("region", { name: "Étape 1 · Commande" });
    await expect(first.getByLabel("Action")).toHaveValue("upsert");
    await button(page, "Créer la transaction").click();
    await expect(first.getByText("À remplir.", { exact: true })).toBeVisible();
    await first.getByLabel("Clé").selectOption({ label: "Numéro" });

    // What can be read and what can be filled in are proposed.
    await write(page, 1, "");
    await script(page, 1).pressSequentially('{ "num');
    const proposed = page.getByRole("listbox");
    await expect(proposed).toContainText("numberNuméro");
    await accept(page);
    await script(page, 1).pressSequentially("$.ev");
    await expect(proposed).toContainText("le message reçu");
    await accept(page);
    await script(page, 1).pressSequentially(".");
    await expect(proposed).toContainText(".numero");
    await expect(proposed).toContainText(".lignes");
    await expect(proposed).toContainText("._external_id");
    await shot(page, "2-proposals");
    await accept(page);
    await expect(script(page, 1)).toHaveText('{ "number": $.event.numero');
    await write(page, 1, ORDER_SCRIPT);

    await button(page, "Ajouter une étape").click();
    const second = page.getByRole("region", { name: "Étape 2 · Lignes" });
    await expect(second).toContainText("Rattachée à l'ID de l'étape 1.");
    await second.getByLabel("Clé").selectOption({ label: "Article" });
    await script(page, 2).press("ControlOrMeta+a");
    await script(page, 2).pressSequentially("$.step_1.");
    await expect(proposed).toContainText("idID de la fiche");
    await page.keyboard.press("Escape");

    // A badly written script is not saved, and says where.
    await write(page, 2, LINES_SCRIPT.replace('$.article,', "$.article"));
    await button(page, "Créer la transaction").click();
    await expect(second.getByRole("alert")).toContainText(/Étape 2\s: Script incorrect\s: erreur à la ligne 5, colonne \d+\./);
    await shot(page, "3-script-refused");
    await write(page, 2, LINES_SCRIPT);
    await button(page, "Créer la transaction").click();
    await expect(page.getByText("La transaction est créée. Elle s'applique aux prochains messages.")).toBeVisible();
    await expect(family.getByRole("link", { name: /commande\.creee/ })).toBeVisible();
    await expect(page.getByText("Si une étape échoue, rien n'est enregistré.")).toBeVisible();
    await shot(page, "1-transaction");
    await page.setViewportSize({ width: 375, height: 800 });
    expect(await over()).toBe(0);
    await shot(page, "4-transaction-phone");
    await page.setViewportSize({ width: 1280, height: 900 });

    // The order and its lines, once the settings are finished.
    await claire(copy.id, "POST", "/environments/batch/close", { name: "Commandes de la boutique" });
    await send(address, order("C-2026-118", [["Verre à bière 50 cl", 24], ["Plateau rond", 2]]));
    type Orders = { items: { id: string; name: string }[] };
    const orders = async () => (await claire<Orders>(copy.id, "GET", "/records/sales/order")).items;
    await expect.poll(async () => (await orders()).map(({ name }) => name)).toEqual(["Commande C-2026-118"]);
    const [made] = await orders();
    await page.goto(`${HOME}/${copy.slug}/fiches/sales/order/${made!.id}`);
    await expect(page.getByRole("main")).toContainText("Verre à bière 50 cl");
    await expect(page.getByRole("main")).toContainText("boutique-en-ligne a créé la fiche");
    await shot(page, "5-record");

    // A line that is refused: nothing is saved, and the journal says which one.
    await send(address, order("C-2026-119", [["Verre à bière 50 cl", 12], ["Plateau rond", 0]]));
    // Then one whose order was put aside.
    await claire(copy.id, "POST", `/records/sales/order/${made!.id}/archive`);
    await send(address, order("C-2026-118", [["Dessous de verre", 100]]));
    await page.goto(`${HOME}/${copy.slug}/reglages/evenements?objet=incoming`);
    const rows = page.getByRole("main").getByRole("listitem").filter({ hasText: /Message reçu\s: commande\.creee/ });
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(2)).toContainText("Enregistré");
    await expect(rows.nth(0)).toContainText("En erreur");
    await expect(rows.nth(1)).toContainText("En erreur");
    await rows.nth(1).getByRole("button").click();
    await expect(rows.nth(1)).toContainText(/Étape 2 \(Lignes\), élément 2\s: champ «\sQuantité\s»\./);
    await expect(rows.nth(1)).toContainText("Rien n'a été enregistré.");
    await shot(page, "6-journal-refused");
    await rows.nth(1).getByRole("button").first().click();
    await rows.nth(0).getByRole("button").click();
    await expect(rows.nth(0)).toContainText(/Étape 1 \(.+\)\s: la fiche «\sCommande C-2026-118\s» est archivée\./);
    await shot(page, "7-journal-archived");
    await rows.nth(0).getByRole("link", { name: "Voir la fiche archivée" }).click();
    await expect(page.getByRole("heading", { name: "Commande C-2026-118" })).toBeVisible();

    // Who cannot make modules only reads it.
    await claire(copy.id, "POST", "/environments/batch");
    const paul = await pageOf(browser, await member(all, "Paul", ["schemas.write"]));
    await paul.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
    const his = paul.getByRole("navigation", { name: "Quand un évènement arrive" });
    await his.getByRole("button", { name: /Quand un évènement arrive/ }).click();
    await expect(his.getByRole("link", { name: "Nouvelle transaction" })).toHaveCount(0);
    await his.getByRole("link", { name: /commande\.creee/ }).click();
    await expect(paul.getByRole("region", { name: "Étape 2 · Lignes" })).toBeVisible();
    await expect(paul.getByText("Lecture seule")).toBeVisible();
    await expect(button(paul, "Enregistrer")).toHaveCount(0);
    await expect(script(paul, 1)).toContainText("$.event.numero");
    await expect(paul.getByLabel("Action").first()).toBeDisabled();
    await shot(paul, "8-read-only");
    await paul.context().close();
    await page.context().close();
  });

  test("a line that is no longer sent goes away, if the step says so", async ({ browser }) => {
    test.slow();
    const all = await norelia();
    const address = await ready(all);
    const { claire, copy, token } = all;
    const page = await pageOf(browser, token);
    await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
    await page.getByRole("link", { name: "Nouvelle transaction" }).click();
    await page.getByLabel("Évènement reçu").selectOption({ label: "commande.creee" });
    const first = page.getByRole("region", { name: "Étape 1 · Commande" });
    await first.getByLabel("Clé").selectOption({ label: "Numéro" });
    await write(page, 1, ORDER_SCRIPT);
    // Nothing can be missing from an object: a step that deletes archives its record.
    await expect(first.getByLabel("Si une ligne manque")).toHaveCount(0);
    await first.getByLabel("Action").selectOption({ label: "Supprimer" });
    await expect(first).toContainText(/est archivée\s: elle peut être restaurée/);
    await first.getByLabel("Action").selectOption("upsert");

    await button(page, "Ajouter une étape").click();
    const second = page.getByRole("region", { name: "Étape 2 · Lignes" });
    await second.getByLabel("Clé").selectOption({ label: "Article" });
    await write(page, 2, LINES_SCRIPT);
    const missing = second.getByLabel("Si une ligne manque");
    await expect(missing).toHaveValue("keep");
    await missing.selectOption({ label: "La supprimer" });
    await expect(second).toContainText("Seules les lignes de cette fiche peuvent être supprimées.");
    await button(page, "Créer la transaction").click();
    await expect(page.getByText("La transaction est créée. Elle s'applique aux prochains messages.")).toBeVisible();
    await expect(missing).toHaveValue("delete");
    await expect(button(page, "Enregistrer")).toHaveCount(0);
    await second.scrollIntoViewIfNeeded();
    await shot(page, "1-missing-line");
    await page.setViewportSize({ width: 375, height: 800 });
    await shot(page, "2-missing-line-phone");
    await page.setViewportSize({ width: 1280, height: 900 });

    await claire(copy.id, "POST", "/environments/batch/close", { name: "Lignes retirées" });
    const sent = order("C-2026-120", [["Cadre en chêne", 1], ["Lampe de bureau", 2], ["Vase bleu", 1]]);
    await send(address, sent);
    type Orders = { items: { id: string }[] };
    const orders = async () => (await claire<Orders>(copy.id, "GET", "/records/sales/order")).items;
    await expect.poll(async () => (await orders()).length).toBe(1);
    await send(address, { ...sent, lignes: sent.lignes.slice(1) });
    const [made] = await orders();
    const lines = async () =>
      (await claire<unknown[]>(copy.id, "GET", `/linked/m_sales.order__lines/${made!.id}`)).length;
    await expect.poll(lines).toBe(2);
    await page.goto(`${HOME}/${copy.slug}/fiches/sales/order/${made!.id}`);
    await expect(page.getByRole("main")).toContainText("Lampe de bureau");
    // The history says what it was.
    await expect(page.getByRole("main")).toContainText("Cadre en chêne");
    await shot(page, "3-removed-history");
    await page.context().close();
  });

  test("a script checks the data, with its own words", async ({ browser }) => {
    test.slow();
    const all = await norelia();
    const address = await ready(all);
    const { claire, copy, token } = all;
    const checked = ORDER_SCRIPT.replace(
      '$.event.date',
      'warn($.event.date, datediff($.event.date, "2027-06-01", "day") > 0, "la date de la commande est dans le futur")',
    );
    const lines = `[
  {
    "$source": $.event.lignes,
    "article": $.article,
    "quantity": ensure($.quantite, $.quantite > 0,
      "la quantité de <b>" + $.article + "</b> doit être positive")
  }
]`;
    const exposed = await claire<{ id: string }[]>(copy.id, "GET", "/webhooks/exposed");
    const made = await claire<{ id: string }>(copy.id, "POST", "/transactions/sales", {
      service_id: exposed[0]!.id,
      contract_version: "v1",
      method: "commande.creee",
      steps: [
        { action: "upsert", script: ORDER_SCRIPT, table: "m_sales.order", key: ["number"] },
        { action: "upsert", script: lines, table: "m_sales.order__lines", key: ["article"] },
      ],
    });
    const page = await pageOf(browser, token);
    await page.goto(`${HOME}/${copy.slug}/objets/transactions/${made.id}`);
    // The functions that check are proposed, with what they do.
    await write(page, 1, "");
    await script(page, 1).pressSequentially('{ "day": wa');
    const proposed = page.getByRole("listbox");
    await expect(proposed).toContainText("warn(value, condition, message)");
    await expect(proposed).toContainText("Avertit si la condition n'est pas vraie");
    await shot(page, "20-checks-proposed");
    await accept(page);
    await expect(script(page, 1)).toContainText('"day": warn(');
    await write(page, 1, checked);
    await button(page, "Enregistrer").click();
    await expect(page.getByText("Modifications enregistrées.")).toBeVisible();

    await button(page, "Essayer avec un message").click();
    const zone = page.getByRole("region", { name: "Essayer avec un message" });
    const typed = async (one: object) => {
      await zone.getByRole("textbox", { name: "Message d'exemple" }).fill(JSON.stringify(one, null, 2));
      await page.keyboard.press("Escape");
      await button(page, "Essayer").click();
    };
    const late = { ...order("C-1042", [["Lampe de bureau", 1]]), date: "2027-12-30" };
    await typed(late);
    const result = zone.getByRole("region", { name: "Ce qui serait écrit" });
    await expect(result).toContainText(/Étape 1 \(.+\)\s: la date de la commande est dans le futur/);
    await expect(result).toContainText("Ce message serait enregistré malgré tout.");
    await zone.scrollIntoViewIfNeeded();
    await shot(page, "21-trial-warning");
    const wrong = { ...order("C-1043", [["Lampe de bureau", 1], ["Vase", 0]]), date: "2027-12-30" };
    await typed(wrong);
    // What looks like HTML is a text.
    const refusal = /Étape 2 \(Lignes\), élément 2\s: la quantité de <b>Vase<\/b> doit être positive/;
    await expect(result).toContainText(refusal);
    await expect(result).toContainText("la date de la commande est dans le futur");
    await expect(result).toContainText(/Ce message serait en erreur\s: rien ne serait enregistré\./);
    await shot(page, "22-trial-error");

    await claire(copy.id, "POST", "/environments/batch/close", { name: "Vérifications" });
    await send(address, late);
    await send(address, wrong);
    await send(address, order("C-1044", [["Vase", 2]]));
    await page.goto(`${HOME}/${copy.slug}/reglages/evenements?objet=incoming`);
    const rows = page.getByRole("main").getByRole("listitem").filter({ hasText: /Message reçu\s: commande\.creee/ });
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(1)).toContainText("En erreur");
    await rows.nth(1).getByRole("button").click();
    await expect(rows.nth(1)).toContainText(refusal);
    await expect(rows.nth(1)).toContainText("la date de la commande est dans le futur");
    await shot(page, "23-journal-error");
    await page.getByLabel("Avertissement", { exact: true }).selectOption({ label: "Avec avertissement" });
    await expect(rows).toHaveCount(1);
    await expect(rows.first()).toContainText("Enregistré");
    await expect(rows.first()).toContainText("Avertissement");
    await rows.first().getByRole("button").click();
    await expect(rows.first()).toContainText(/Étape 1 \(.+\)\s: la date de la commande est dans le futur/);
    await shot(page, "24-journal-warning");
    await page.setViewportSize({ width: 375, height: 800 });
    await shot(page, "25-journal-warning-phone");
    await page.context().close();
  });

  test("a record that looks like another one is made, and told in the journal", async ({ browser }) => {
    const all = await norelia();
    const address = await ready(all);
    const { claire, copy, token } = all;
    const near = { key: "near", labels: { fr: "Noms proches" }, fields: ["name"], loose: true };
    const alike = { name: { level: "normal" } };
    await claire(copy.id, "POST", "/schemas/tables/m_sales.order/duplicate_rules", { ...near, alike });
    const exposed = await claire<{ id: string }[]>(copy.id, "GET", "/webhooks/exposed");
    await claire(copy.id, "POST", "/transactions/sales", {
      service_id: exposed[0]!.id,
      contract_version: "v1",
      method: "commande.creee",
      steps: [{ action: "add", script: ORDER_SCRIPT, table: "m_sales.order", key: [] }],
    });
    await claire(copy.id, "POST", "/environments/batch/close", { name: "Ressemblances" });
    await send(address, order("Chaises du Quai", []));
    await send(address, order("Chaises du Quay", []));
    const page = await pageOf(browser, token);
    await page.goto(`${HOME}/${copy.slug}/reglages/evenements?objet=incoming`);
    const rows = page.getByRole("main").getByRole("listitem").filter({ hasText: /Message reçu\s: commande\.creee/ });
    // A warning is known once the message was gone through.
    await expect(rows.filter({ hasText: "Enregistré" })).toHaveCount(2);
    await page.getByLabel("Avertissement", { exact: true }).selectOption({ label: "Avec avertissement" });
    await expect(rows).toHaveCount(1);
    await rows.first().getByRole("button").click();
    await expect(rows.first()).toContainText(/Étape 1 \(.+\)\s: la fiche ressemble à une autre\./);
    await shot(page, "26-journal-alike");
    await rows.first().getByRole("link", { name: "Voir la fiche qui lui ressemble" }).click();
    await expect(page.getByRole("heading", { name: "Commande Chaises du Quai" })).toBeVisible();
    await page.context().close();
  });

  test("a second version of the contract is prepared, taken beside the first one, then alone", async ({ browser }) => {
    test.slow();
    const all = await norelia();
    const { claire, copy, token } = all;
    const cancelled = `  commande.annulee:
    post:
      requestBody: { content: { application/json: { schema: { type: object, properties: { numero: { type: string } } } } } }
`;
    const first = SHOP.replace("components:\n", `${cancelled}components:\n`);
    // The day has another name, the quantity is a text, and so has a method.
    const second = first
      .replace('version: "4"', 'version: "5"')
      .replace("required: [numero, date]", "required: [numero]")
      .replace("date: { type: string", "jour: { type: string")
      .replace("quantite: { type: number }", "quantite: { type: string }")
      .replace("commande.annulee", "commande.supprimee");
    const address = await ready(all, first, ["commande.creee", "commande.annulee"]);
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    const [service] = (await ask<{ services: { id: string }[] }>("GET", "/webhooks")).services;
    const step = { table: "m_sales.order", action: "upsert", key: ["number"] };
    const number = '{ "name": "Commande " + $.event.numero, "number": $.event.numero }';
    for (const [method, script] of [["commande.creee", ORDER_SCRIPT], ["commande.annulee", number]] as const) {
      const made = { service_id: service!.id, contract_version: "v1", method, steps: [{ ...step, script }] };
      await ask("POST", "/transactions/sales", made);
    }
    const page = await pageOf(browser, token);
    const over = () =>
      page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    const home = `${HOME}/${copy.slug}/reglages/services-webhook/${service!.id}`;
    await page.goto(home);
    const one = page.getByRole("region", { name: "Version du contrat" });
    await expect(one.getByRole("row")).toHaveCount(2);
    await expect(one).toContainText("2 prêtes");
    await expect(page.getByLabel("Si la version est inconnue")).toHaveCount(0);

    // The same contract adds nothing.
    await one.getByRole("button", { name: "Ajouter une version" }).click();
    const adding = page.getByRole("dialog");
    await expect(button(page, "Ajouter cette version")).toBeDisabled();
    await adding.getByLabel("Contrat", { exact: true }).selectOption({ label: "boutique.yaml" });
    await expect(adding).toContainText("Ce contrat est le même que celui de v1. Il n'y a rien à ajouter.");
    await shot(page, "1-same");
    const file = { name: "boutique-5.yaml", mimeType: "text/yaml", buffer: Buffer.from(second) };
    await adding.locator("input[type=file]").setInputFiles(file);
    await expect(adding).toContainText("Ce qui change par rapport à v1");
    await expect(adding.getByRole("listitem").filter({ hasText: "jour" })).toContainText("Ajouté");
    await shot(page, "2-add");
    await button(page, "Ajouter cette version").click();

    // What changes, and what someone has to do for it.
    const two = page.getByRole("region", { name: "Deux versions du contrat" });
    await expect(two.getByRole("row", { name: /^v2/ })).toContainText("1 à revoir");
    await expect(two.getByRole("row", { name: /^v2/ })).toContainText("En préparation");
    await expect(page.getByRole("heading", { name: "Contrat de v2" })).toBeVisible();
    await expect(page.getByLabel("Exposer commande.supprimee")).not.toBeChecked();
    const changes = page.getByRole("region", { name: "Ce qui change avec v2" });
    await expect(changes.getByRole("listitem").filter({ hasText: "commande.annulee" })).toContainText("Retiré");
    await expect(changes).toContainText(/commande\.creee\s: la transaction lit date\. Elle est à revoir\./);
    await shot(page, "3-two-versions");
    await changes.getByRole("button", { name: "Copier le réglage de commande.annulee" }).click();
    await page.getByLabel("Méthode de v2").selectOption("commande.supprimee");
    await shot(page, "4-copy");
    await button(page, "Copier le réglage").click();
    await expect(page.getByLabel("Exposer commande.supprimee")).toBeChecked();
    await expect(two.getByRole("row", { name: /^v2/ })).toContainText("1 prête, 1 à revoir");

    // The changes do not end before it is corrected.
    await button(page, "J'ai fini de modifier").click();
    await page.getByLabel(/^Qu'avez-vous changé/).fill("La v2");
    await button(page, "Enregistrer la version").click();
    await expect(page.getByRole("dialog")).toContainText(
      /Transactions à revoir avant de terminer\s: «\scommande\.creee · Boutique en ligne v2\s»\./,
    );
    await shot(page, "5-not-yet");
    await button(page, "Annuler").click();
    await changes.getByRole("link", { name: "commande.creee" }).click();
    const review = page.getByRole("region", { name: "À revoir" });
    await expect(review).toContainText(/Étape 1, ligne 4\s: lit «\sdate\s», que le contrat n'a plus\./);
    await shot(page, "6-review");
    await write(page, 1, ORDER_SCRIPT.replace("event.date", "event.jour"));
    await button(page, "Enregistrer").click();
    await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
    await expect(review).toHaveCount(0);
    const family = page.getByRole("navigation", { name: "Quand un évènement arrive" });
    await expect(family.getByRole("link", { name: "commande.creee Boutique en ligne v1" })).toBeVisible();

    // Each one is known by its contract, or by what the message says.
    await page.goto(home);
    await page.getByLabel("Où lire la version").selectOption("field");
    await page.getByLabel("Champ de la version").fill("version");
    await page.getByLabel("Si la version est inconnue").selectOption("newest");
    await expect(button(page, "Ajouter une version")).toBeDisabled();
    await shot(page, "7-recognise");
    await button(page, "Enregistrer").click();
    await expect(page.getByRole("link", { name: "Ajouter un service" })).toBeVisible();
    await ask("POST", "/environments/batch/close", { name: "Deux versions" });
    await send(address, { _type: "commande.creee", numero: "C-1", date: "2026-12-30" });
    await send(address, { _type: "commande.creee", numero: "C-2", jour: "2026-12-31" });
    await send(address, { _type: "commande.creee", numero: "C-3", date: "2026-12-30", version: "v9" });
    await expect
      .poll(async () => (await ask<{ items: unknown[] }>("GET", "/records/sales/order")).items.length)
      .toBe(2);
    await page.goto(`${HOME}/${copy.slug}/reglages/evenements?objet=incoming`);
    const messages = page.getByRole("listitem").filter({ hasText: "Message reçu" });
    await expect(messages).toHaveCount(3);
    await expect(messages.first()).toContainText("En erreur");
    await messages.first().getByRole("button").first().click();
    await expect(messages.first()).toContainText(/Le message annonce une version inconnue\s: «\sv9\s»\./);
    await messages.nth(1).getByRole("button").first().click();
    await expect(messages.nth(1)).toContainText(/v2 · la seule (que le message respecte|qui décrit tous ses champs)/);
    await shot(page, "8-journal");

    // The first one goes away, and what goes with it is said.
    await ask("POST", "/environments/batch");
    await page.goto(home);
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(two.getByRole("row", { name: /^Version v2/ })).toBeVisible();
    expect(await over()).toBeLessThanOrEqual(0);
    await shot(page, "9-phone");
    await page.setViewportSize({ width: 1280, height: 900 });
    await two.getByRole("button", { name: "Supprimer v1" }).click();
    const removing = page.getByRole("dialog");
    await expect(removing).toContainText(
      "Une fois ces changements appliqués en production, seuls les messages de v2 seront acceptés.",
    );
    await expect(removing).toContainText("Aucun message en erreur.");
    await shot(page, "10-remove");
    await removing.getByRole("button", { name: "Supprimer v1" }).click();
    await expect(one.getByRole("row")).toHaveCount(2);
    await expect(one.getByRole("row", { name: /^v2/ })).toContainText("2 prêtes");
    await expect(one.getByRole("button", { name: /^Supprimer/ })).toHaveCount(0);
  });

  test("a message makes its account, found by the duplicate rules", async ({ browser }) => {
    test.slow();
    const all = await norelia();
    await ready(all, SHOP, ["commande.creee"], ["base"]);
    const { claire, copy, token } = all;
    const rule = { key: "name", labels: { fr: "Même nom" }, fields: ["name"], loose: true };
    await claire(copy.id, "POST", "/schemas/tables/accounts/duplicate_rules", rule);
    const page = await pageOf(browser, token);
    await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
    const family = page.getByRole("navigation", { name: "Quand un évènement arrive" });
    await family.getByRole("link", { name: "Nouvelle transaction" }).click();
    await page.getByLabel("Évènement reçu").selectOption({ label: "commande.creee" });
    const step = (name: string) => page.getByRole("region", { name });
    await step("Étape 1 · Commande").getByLabel("Table").selectOption({ label: "Compte" });
    // No key to choose: the rules of the accounts find it.
    const first = step("Étape 1 · Compte");
    await expect(first.getByText(/Sans clé, les règles de doublons/)).toBeVisible();
    await write(page, 1, '{ "name": "Client " + $.event.numero, "country": "FR" }');
    await button(page, "Ajouter une étape").click();
    await step("Étape 2 · Commande").getByLabel("Table").selectOption({ label: "Adresse" });
    const second = step("Étape 2 · Adresse");
    await second.getByLabel("Clé").selectOption({ label: "Type" });
    await write(page, 2, '{ "kind": "billing", "line1": "12 rue des Lilas", "city": "Lyon", "country": "FR" }');
    await button(page, "Essayer avec un message").click();
    await button(page, "Essayer").click();
    const result = page.getByRole("region", { name: "Ce qui serait écrit" });
    await expect(result).toContainText("Essai réussi. Rien n'a été enregistré.");
    await expect(result.getByRole("row", { name: /Client numero/ })).toContainText(/Pays\s: France/);
    await expect(result.getByRole("row", { name: /Facturation/ })).toContainText(/Ville\s: Lyon/);
    await shot(page, "10-transaction-compte");
    await page.setViewportSize({ width: 390, height: 844 });
    await shot(page, "11-transaction-compte-telephone");
    await page.setViewportSize({ width: 1280, height: 900 });
    await button(page, "Créer la transaction").click();
    await expect(page.getByText(/La transaction est créée/)).toBeVisible();
    await page.close();
  });

  test("a message is tried before anything is saved", async ({ browser }) => {
    test.slow();
    const all = await norelia();
    const address = await ready(all);
    const { claire, copy, token } = all;
    // One order is there already.
    const exposed = await claire<{ id: string }[]>(copy.id, "GET", "/webhooks/exposed");
    const step = { action: "upsert", script: ORDER_SCRIPT, table: "m_sales.order", key: ["number"] };
    const lines = { action: "upsert", script: LINES_SCRIPT, table: "m_sales.order__lines", key: ["article"] };
    const made = await claire<{ id: string }>(copy.id, "POST", "/transactions/sales", {
      service_id: exposed[0]!.id,
      contract_version: "v1",
      method: "commande.creee",
      steps: [step, lines],
    });
    await claire(copy.id, "POST", "/environments/batch/close", { name: "Commandes" });
    await send(address, order("C-1042", [["Lampe de bureau", 1], ["Cadre en chêne", 1]]));
    type Orders = { items: { id: string; name: string }[] };
    const orders = async () => (await claire<Orders>(copy.id, "GET", "/records/sales/order")).items;
    await expect.poll(async () => (await orders()).length).toBe(1);
    await claire(copy.id, "POST", "/environments/batch");

    const page = await pageOf(browser, token);
    await page.goto(`${HOME}/${copy.slug}/objets/transactions/${made.id}`);
    const second = page.getByRole("region", { name: "Étape 2 · Lignes" });
    // Without saving it.
    await second.getByLabel("Si une ligne manque").selectOption({ label: "La supprimer" });
    await button(page, "Essayer avec un message").click();
    const zone = page.getByRole("region", { name: "Essayer avec un message" });
    const message = zone.getByRole("textbox", { name: "Message d'exemple" });
    // Made from the contract, and it works as it is.
    await expect(message).toContainText('"_type": "commande.creee"');
    await expect(message).toContainText('"date": "2026-12-30"');
    await expect(message).toContainText('"article": "article"');
    await button(page, "Essayer").click();
    const result = zone.getByRole("region", { name: "Ce qui serait écrit" });
    await expect(result).toContainText("Essai réussi. Rien n'a été enregistré.");
    await expect(result.getByRole("row", { name: /Commande numero/ })).toContainText("Ajoutée");

    const typed = async (one: object) => {
      await message.fill(JSON.stringify(one, null, 2));
      await page.keyboard.press("Escape");
    };
    await typed(order("C-1042", [["Lampe de bureau", 2], ["Vase bleu", 1]]));
    // What was tried is no longer what is there.
    await expect(result.getByRole("table")).toHaveCount(0);
    await button(page, "Essayer").click();
    const row = (name: string) => result.getByRole("row", { name: new RegExp(name) });
    await expect(row("Commande C-1042")).toContainText("Inchangée");
    await expect(row("Lampe de bureau")).toContainText("Modifiée");
    await expect(row("Lampe de bureau")).toContainText(/Quantité\s: 1 → 2/);
    await expect(row("Vase bleu")).toContainText("Ajoutée");
    await expect(row("Cadre en chêne")).toContainText("Supprimée");
    await zone.scrollIntoViewIfNeeded();
    await shot(page, "4-trial");
    const beside = async (width: number) => {
      await page.setViewportSize({ width, height: 900 });
      const [left, right] = [(await message.boundingBox())!, (await result.boundingBox())!];
      return right.x > left.x + left.width;
    };
    expect(await beside(1280)).toBe(true);
    expect(await beside(375)).toBe(false);
    const over = () =>
      page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(await over()).toBe(0);
    await shot(page, "5-trial-phone");
    await page.setViewportSize({ width: 1280, height: 900 });

    // A step that fails, with what the one before would have done.
    await typed(order("C-1043", [["Lampe de bureau", 2], ["Vase bleu", 0]]));
    await button(page, "Essayer").click();
    await expect(result).toContainText(/Étape 2 \(Lignes\), élément 2\s: champ «\sQuantité\s»\./);
    await expect(result).toContainText(/Ce message serait en erreur\s: rien ne serait enregistré\./);
    await expect(row("Commande C-1043")).toContainText("Ajoutée");
    await expect(result.getByRole("row")).toHaveCount(2);
    await shot(page, "6-trial-failed");

    // Off the contract: the field is named.
    const { numero: _, ...incomplete } = order("C-1044", []);
    await typed({ ...incomplete, date: 2026 });
    await button(page, "Essayer").click();
    await expect(result).toContainText(/Champs obligatoires absents\s: numero\./);
    await expect(result).toContainText(/Champs d'un autre type que dans le contrat\s: date\./);
    await shot(page, "7-trial-off-contract");
    await message.fill("bonjour");
    await button(page, "Essayer").click();
    await expect(zone).toContainText("Ce texte n'est pas un message");

    // A badly written script says where, in its step.
    await write(page, 2, LINES_SCRIPT.replace("$.article,", "$.article"));
    await expect(zone.getByRole("alert")).toHaveCount(0);
    await typed(order("C-1042", []));
    await button(page, "Essayer").click();
    await expect(second.getByRole("alert")).toContainText(/Étape 2\s: Script incorrect\s: erreur à la ligne 5/);

    // Nothing of all this is there.
    expect((await orders()).map(({ name }) => name)).toEqual(["Commande C-1042"]);
    await page.reload();
    await expect(second.getByLabel("Si une ligne manque")).toHaveValue("keep");

    // Who cannot change it has nothing to try, and nor does anyone once it is finished.
    await claire(copy.id, "POST", "/environments/batch/close", { name: "Rien" });
    await page.reload();
    await expect(second).toBeVisible();
    await expect(button(page, "Essayer avec un message")).toHaveCount(0);
    await page.context().close();
  });
});
