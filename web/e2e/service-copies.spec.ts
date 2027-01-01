/** A second shop sends what the first one sends: its service can start with what was set for it. */
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3163";
const HOME = `http://${ADDRESS}`;
const expect = base.configure({ timeout: 15_000 });

const SHOP = `openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
  commande.creee: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } } } }
  commande.payee: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } } } }
  client.modifie: { post: { requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Client" } } } } } }
components:
  schemas:
    Commande:
      type: object
      required: [numero, date]
      properties:
        numero: { type: string }
        date: { type: string, format: date }
        client: { $ref: "#/components/schemas/Client" }
    Client:
      type: object
      properties:
        email: { type: string, format: email }
        nom: { type: string }
`;
/** The same one, exported by someone else. */
const again = `# Boutique de Lyon\n${SHOP.replace(/(.*info.*\n)(webhooks:\n(?: {2}.*\n){3})(components:\n[^]*)$/, "$1$3$2")}`;
/** Another version: orders are numbered otherwise, and nobody says when a customer changes. */
const next = SHOP.replace('version: "4"', 'version: "5"')
  .replace(/ {2}client\.modifie.*\n/, "")
  .replaceAll("numero", "reference");

const button = (page: Page, name: string | RegExp) => page.getByRole("button", { name, exact: true });
const proposal = (page: Page) => page.getByRole("region", { name: "Contrat déjà utilisé" });
const mixed = (page: Page) =>
  page.getByRole("region", { name: "Deux expéditeurs pourraient modifier la même fiche" });
const sender = (page: Page) => page.getByRole("textbox", { name: "Expéditeur", exact: true });
const waiting = (page: Page) => page.getByRole("region", { name: /restent à copier/ });

/** In « Modules », a family that has items is closed. */
const openFamily = (page: Page) =>
  page.getByRole("navigation", { name: "Quand un évènement arrive" })
    .getByRole("button", { name: /Quand un évènement arrive/ }).click();

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

// Each one installs its company, in turn at the same address.
test.describe("a service starts with what another one has", () => {
  test.describe.configure({ mode: "default" });
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("service_copies", ADDRESS, {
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

  /** « Boutique de Paris », whose orders and customers are saved, in a batch that stays open. */
  async function ready() {
    const all = await norelia();
    const { claire, copy } = all;
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    await ask("POST", "/environments/batch");
    await ask("POST", "/schemas/modules", { key: "sales", labels: { fr: "Ventes" }, descriptions: {}, needs: [] });
    const objects = [
      ["order", "Commande", "Commandes", [["number", "Numéro", "text"], ["day", "Date", "date"]]],
      ["customer", "Client", "Clients", [["email", "E-mail", "text"]]],
    ] as const;
    for (const [key, one, several, fields] of objects) {
      await ask("POST", "/schemas/modules/sales/objects", { key, labels: { fr: one }, plurals: { fr: several } });
      const { id } = await ask<{ id: string }>("PUT", `/schemas/tables/m_sales.${key}`);
      for (const [field, name, type] of fields) {
        await ask("POST", `/schemas/${id}/fields`, { key: field, labels: { fr: name }, type, multiple: false });
      }
    }
    const add = (name: string, text: string) => ask<{ id: string }>("POST", "/webhooks/contracts", { name, text });
    const contract = await add("boutique-paris.yaml", SHOP);
    const proof = {
      kind: "hmac", algorithm: "sha256", signed: "body", separator: ".", encoding: "hex",
      header: "X-Signature", prefix: "", timestamp_header: "X-Timestamp",
    };
    const paris = await ask<{ id: string; contract_version: string }>("POST", "/webhooks/services", {
      name: "Boutique de Paris",
      personal: {},
      exposed: ["commande.creee", "commande.payee", "client.modifie"],
      source: { from: "space", contract_id: contract.id },
      reception: { method_source: "field", method_name: "_type", proof },
    });
    const order = `{ "name": "Commande " + $.event.numero, "number": $.event.numero, "day": $.event.date }`;
    const steps = [
      ["commande.creee", "m_sales.order", "number", order],
      ["commande.payee", "m_sales.order", "number", order],
      ["client.modifie", "m_sales.customer", "email", `{ "name": $.event.nom, "email": $.event.email }`],
    ] as const;
    for (const [method, table, key, script] of steps) {
      const step = { table, action: "upsert", key: [key], script };
      const { id: service_id, contract_version } = paris;
      await ask("POST", "/transactions/sales", { service_id, contract_version, method, steps: [step] });
    }
    type Transaction = { id: string; service_id: string; method: string; steps: { key: string[] }[] };
    const keys = async (service: string) =>
      Object.fromEntries(
        (await ask<Transaction[]>("GET", "/transactions"))
          .filter(({ service_id }) => service_id === service)
          .map(({ method, steps: [step] }) => [method, step!.key.join()]),
      );
    return { all, paris, ask, add, keys };
  }

  /** The page of a new service, with this contract of the space. */
  async function start(page: Page, slug: string, file: string) {
    await page.goto(`${HOME}/${slug}/reglages/services-webhook/nouveau`);
    await page.getByLabel("Nom du service").fill("Boutique de Lyon");
    await page.getByLabel("Contrats entrants").check();
    await page.getByLabel("Contrat", { exact: true }).selectOption({ label: file });
  }
  const idOf = (page: Page) => page.url().split("/").at(-1)!.split("?")[0]!;

  test("the same contract: someone says what is copied", async ({ browser }) => {
    test.slow();
    const { all, paris, add, keys } = await ready();
    const { copy, token } = all;
    await add("boutique-lyon.yaml", again);
    const page = await pageOf(browser, token);
    await start(page, copy.slug, "boutique-lyon.yaml");
    await expect(proposal(page)).toContainText(/Ce contrat est déjà utilisé par «\sBoutique de Paris\s»\./);
    await shot(page, "1-proposal");
    await page.setViewportSize({ width: 375, height: 800 });
    const over = () =>
      page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(await over()).toBe(0);
    await shot(page, "9-proposal-phone");
    await page.setViewportSize({ width: 1280, height: 900 });

    // Whoever says no starts from nothing.
    await button(page, "Partir de rien").click();
    await expect(proposal(page)).toHaveCount(0);
    await expect(page.getByText("0 sur 3 exposée")).toBeVisible();

    await start(page, copy.slug, "boutique-lyon.yaml");
    await button(page, /^Copier les réglages de «\sBoutique de Paris\s»$/).click();
    await expect(mixed(page)).toContainText(/commande\.creee\s: table Commandes, clé Numéro/);
    await expect(mixed(page)).toContainText(/Le champ «\sExpéditeur\s» est créé dans la table Commandes\./);
    await expect(mixed(page).getByRole("checkbox")).toBeChecked();
    await sender(page).fill("boutique-lyon");
    await shot(page, "4-sender-warning");
    await page.setViewportSize({ width: 375, height: 800 });
    expect(await over()).toBe(0);
    await shot(page, "9-copy-phone");
    await page.setViewportSize({ width: 1280, height: 900 });
    await button(page, "Créer le service avec ces réglages").click();

    // All is there, but what only this sender can say.
    await expect(page).toHaveURL(/\/reglages\/services-webhook\/[0-9a-f-]{36}/);
    await expect(page.getByText("3 sur 3 exposées")).toBeVisible();
    await expect(sender(page)).toHaveValue("boutique-lyon");
    await expect(page.getByLabel("Adresse de réception")).toHaveValue(/\/api\/incoming\/webhooks\//);
    await expect(waiting(page)).toHaveCount(0);
    await shot(page, "5-copied");
    const withSender = {
      "commande.creee": "number,sender",
      "commande.payee": "number,sender",
      "client.modifie": "email,sender",
    };
    expect(await keys(idOf(page))).toEqual(withSender);
    expect((await keys(paris.id))["commande.creee"]).toBe("number");
    await page.context().close();
  });

  test("the transactions are copied afterwards, by someone who may", async ({ browser }) => {
    test.slow();
    const { all, add, keys } = await ready();
    const { copy, token } = all;
    await add("boutique-lyon.yaml", again);
    const page = await pageOf(browser, token);
    // An administrator has each right today: the server would say it this way.
    await page.route("**/api/webhooks/recognise", async (route) => {
      const response = await route.fetch();
      const offers = (await response.json()) as object[];
      await route.fulfill({ response, json: offers.map((one) => ({ ...one, with_transactions: false })) });
    });
    await start(page, copy.slug, "boutique-lyon.yaml");
    await button(page, /^Copier les réglages de «\sBoutique de Paris\s»$/).click();
    await expect(page.getByText(/Ses 3 transactions ne seront pas copiées\s: il faut le droit/)).toBeVisible();
    await expect(mixed(page)).toHaveCount(0);
    await sender(page).fill("boutique-lyon");
    await shot(page, "6-without-the-right");
    await button(page, "Créer le service avec ces réglages").click();
    await expect(page).toHaveURL(/\/reglages\/services-webhook\/[0-9a-f-]{36}/);
    await expect(waiting(page)).toBeVisible();
    await shot(page, "7-waiting");
    const service = idOf(page);
    expect(await keys(service)).toEqual({});

    // Paul makes modules, and does not administer: he only sees what he can do.
    const paul = await pageOf(browser, await member(all, "Paul", ["schemas.write", "schemas.create_modules"]));
    await paul.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
    await openFamily(paul);
    await paul.getByRole("link", { name: /Boutique de Lyon\s+3 transactions à copier/ }).click();
    await expect(waiting(paul)).toBeVisible();
    await expect(sender(paul)).toHaveCount(0);
    await expect(mixed(paul)).toBeVisible();
    await shot(paul, "8-transactions-afterwards");
    await paul.setViewportSize({ width: 375, height: 800 });
    await shot(paul, "9-transactions-afterwards-phone");
    await button(paul, "Copier les transactions").click();
    await expect(paul.getByText("Aucune transaction à copier pour ce service.")).toBeVisible();
    expect(Object.keys(await keys(service))).toHaveLength(3);
    await paul.context().close();
    await page.context().close();
  });

  test("one service among several, and another version", async ({ browser }) => {
    test.slow();
    const { all, ask, add } = await ready();
    const { copy, token } = all;
    const file = await add("boutique-v5.yaml", next);
    await ask("POST", "/webhooks/services", {
      name: "Boutique de Nantes",
      personal: {},
      exposed: ["commande.creee"],
      source: { from: "space", contract_id: file.id },
    });
    const page = await pageOf(browser, token);
    await start(page, copy.slug, "boutique-v5.yaml");
    const choices = proposal(page).getByRole("radio");
    await expect(choices).toHaveCount(2);
    // The one that has this very contract comes first.
    await expect(proposal(page).getByRole("radio", { name: /Boutique de Nantes/ })).toBeChecked();
    await proposal(page).getByRole("radio", { name: /Boutique de Paris/ }).check();
    await shot(page, "2-several");
    await button(page, /^Copier les réglages de «\sBoutique de Paris\s»$/).click();
    await expect(page.getByRole("heading", { name: /Ce qui change par rapport au contrat/ })).toBeVisible();
    await expect(page.getByRole("main")).toContainText("client.modifie");
    await sender(page).fill("boutique-lyon");
    await shot(page, "3-another-version");
    await button(page, "Créer le service avec ces réglages").click();
    await expect(page).toHaveURL(/\/reglages\/services-webhook\/[0-9a-f-]{36}/);
    // What no longer works waits for someone, as with a second version.
    await expect(page.getByText("2 à revoir")).toBeVisible();
    await expect(page.getByRole("main")).toContainText(/commande\.creee\s:[^]*numero/);
    await shot(page, "3-another-version-copied");
    await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
    await openFamily(page);
    await expect(page.getByRole("link", { name: /commande\.creee.*À revoir/ })).toBeVisible();
    await page.context().close();
  });
});
