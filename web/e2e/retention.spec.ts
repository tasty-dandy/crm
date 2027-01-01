/** How long the messages received are kept, and what someone is told before that changes. */
import { createHmac } from "node:crypto";
import { expect as base, type Page, test } from "@playwright/test";
import { psql } from "./company.ts";
import { DATABASE_URL } from "./environment.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3193";
const HOME = `http://${ADDRESS}`;
const SECRET = "un secret que seule la boutique connaît";
const CLIENT = "#/components/schemas/Client";
const SERVICES = "reglages/services-webhook";
const expect = base.configure({ timeout: 15_000 });

const SHOP = `openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
  commande.creee:
    post:
      description: Envoie la commande avec son client.
      requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } }
components:
  schemas:
    Commande:
      type: object
      required: [numero]
      properties:
        numero: { type: string }
        date: { type: string, format: date }
        client: { $ref: "#/components/schemas/Client" }
    Client:
      type: object
      required: [nom]
      properties:
        nom: { type: string }
        email: { type: string, format: email }
`;
const order = (numero: string, client: object) => ({ _type: "commande.creee", numero, client });
const PORT = { nom: "Claire Morvan", email: "claire.morvan@example.com" };

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}
async function onPhone(page: Page, name: string) {
  await page.setViewportSize({ width: 375, height: 800 });
  const over = () =>
    page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect(await over()).toBe(0);
  await shot(page, name);
  await page.setViewportSize({ width: 1280, height: 900 });
}

const databaseAt = (name: string) => Object.assign(new URL(DATABASE_URL), { pathname: `/${name}` }).href;

/** As if this message had come so many days before. */
function age(tenant: string, message: string, days: number) {
  const named = psql(
    databaseAt("crm_e2e_retention"),
    `SELECT database_name FROM system.tenants WHERE id = '${tenant}'`,
  );
  const before = `make_interval(days => ${days})`;
  psql(
    databaseAt(named),
    `UPDATE kernel.incoming SET received_at = received_at - ${before} WHERE event_id = '${message}';
     UPDATE kernel.incoming_retention SET due_at = due_at - ${before} WHERE event_id = '${message}'`,
  );
}

test.describe("messages received", () => {
  // One after the other: each one has the whole CRM.
  test.describe.configure({ mode: "default" });
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("retention", ADDRESS, {
      CRM_PUBLIC_URL: HOME,
      CRM_SECRET_KEY: "ab".repeat(32),
      CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    });
  });
  test.afterEach(async () => {
    await stop();
    git.stop();
  });
  const { norelia, pageOf } = copiesOn(HOME, () => git);

  type Ask = <T>(method: string, path: string, body?: unknown) => Promise<T>;

  /** A shop whose clients have an e-mail that is marked. */
  async function shopOf(ask: Ask) {
    const contract = await ask<{ id: string }>("POST", "/webhooks/contracts", { name: "boutique.yaml", text: SHOP });
    const proof = {
      kind: "hmac", algorithm: "sha256", signed: "body", separator: ".", encoding: "hex",
      header: "X-Signature", prefix: "", timestamp_header: "X-Timestamp",
    };
    const service = await ask<{ id: string; version: number }>("POST", "/webhooks/services", {
      name: "Boutique en ligne",
      personal: { [CLIENT]: ["email"] },
      exposed: ["commande.creee"],
      source: { from: "space", contract_id: contract.id },
      reception: { method_source: "field", method_name: "_type", proof },
    });
    await ask("PUT", `/webhooks/services/${service.id}/secret`, { secret: SECRET });
    const { token } = await ask<{ token: string }>("GET", `/webhooks/services/${service.id}/receiver`);
    const send = async (message: object) => {
      const body = JSON.stringify(message);
      const signature = createHmac("sha256", SECRET).update(body).digest("hex");
      const headers = { "x-signature": signature };
      const answer = await fetch(`${HOME}/api/incoming/webhooks/${token}`, { method: "POST", headers, body });
      expect(answer.status).toBe(200);
      return ((await answer.json()) as { event_id: string }).event_id;
    };
    return { service, send };
  }

  test("what is about people goes at its date", async ({ browser }) => {
    test.slow();
    const { claire, token } = await norelia();
    // Without any copy, what is changed here counts at once.
    type Tenant = { id: string; name: string; slug: string };
    type Me = { customers: { id: string }[]; tenants: Tenant[] };
    const { customers } = await claire<Me>("", "GET", "/auth/me");
    await claire("", "POST", "/auth/tenants", { customer_id: customers[0]!.id, name: "Atelier" });
    let atelier: Tenant | undefined;
    await expect
      .poll(
        async () => {
          atelier = (await claire<Me>("", "GET", "/auth/me")).tenants.find(({ name }) => name === "Atelier");
          return Boolean(atelier);
        },
        { timeout: 30_000 },
      )
      .toBe(true);
    const { id, slug } = atelier!;
    const ask: Ask = (method, path, body) => claire(id, method, path, body);
    const { service, send } = await shopOf(ask);
    const old = await send(order("C-1041", PORT));
    await send(order("C-1042", PORT));
    age(id, old, 40);

    const page = await pageOf(browser, token);
    const open = (path: string) => page.goto(`${HOME}/${slug}/${path}`);
    // The longest that the company allows.
    await open(SERVICES);
    const maximum = page.getByLabel(/^Durée maximale de conservation des messages/);
    await expect(maximum).toHaveValue("");
    await maximum.fill("0");
    await button(page, "Enregistrer").click();
    await expect(page.getByText(/Un message n'est jamais gardé pour toujours/)).toBeVisible();
    await maximum.fill("365");
    await button(page, "Enregistrer").click();
    await expect(page.getByText("Enregistré.")).toBeVisible();
    await shot(page, "01-maximum");
    await onPhone(page, "02-maximum-phone");

    // Ninety days, and always an end.
    await page.getByRole("link", { name: "Boutique en ligne" }).click();
    const card = page.getByRole("region", { name: "Durée de conservation des messages" });
    const days = card.getByLabel(/^Après/);
    await expect(days).toHaveValue("90");
    await expect(card).toContainText(/365 jours au maximum\s: c'est la limite de l'entreprise\./);
    await expect(card.getByRole("combobox").getByRole("option")).toHaveText([
      /Anonymiser les champs «\sRGPD\s»/,
      "Effacer le message",
    ]);
    await shot(page, "03-service");
    await onPhone(page, "04-service-phone");
    const save = button(page, "Enregistrer");
    await days.fill("0");
    await save.click();
    await expect(card.getByText(/Un message n'est jamais gardé pour toujours/)).toBeVisible();
    await days.fill("400");
    await save.click();
    await expect(days).toHaveAccessibleDescription(/365 jours au maximum/);
    await shot(page, "05-refused");

    // Whoever gives up changes nothing.
    await days.fill("30");
    await save.click();
    const asked = page.getByRole("dialog");
    await expect(asked).toContainText("2 messages déjà reçus sont concernés");
    await expect(asked).toContainText(/1 message sera anonymisé ou effacé tout de suite/);
    await shot(page, "06-confirm");
    await asked.getByRole("button", { name: "Annuler" }).click();
    type Service = { retention_days: number };
    const kept = () => ask<Service>("GET", `/webhooks/services/${service.id}`);
    expect((await kept()).retention_days).toBe(90);
    await save.click();
    await asked.getByRole("button", { name: "Enregistrer et recalculer" }).click();
    await expect(page.getByRole("link", { name: "Ajouter un service" })).toBeVisible();
    expect((await kept()).retention_days).toBe(30);

    // The journal says what was done, and what will be.
    type Event = { incoming: { retention: { done: string | null } } };
    const done = async () => (await ask<Event>("GET", `/events/${old}`)).incoming.retention.done;
    await expect.poll(done).toBe("anonymised");
    await open("reglages/evenements?objet=incoming");
    const lines = page.getByRole("main").getByRole("listitem");
    await expect(lines.filter({ hasText: /RGPD\s+Anonymisé le/ })).toHaveCount(1);
    await expect(lines.filter({ hasText: /RGPD\s+sera anonymisé le/ })).toHaveCount(1);
    await lines.filter({ hasText: "Anonymisé le" }).getByRole("button").first().click();
    const about = lines.filter({ hasText: "Anonymisé le" });
    await expect(about).toContainText(/Propriétés marquées RGPD\s: client\.email/);
    await expect(about).toContainText("Les fiches créées par ce message n'ont pas changé.");
    await expect(about).toContainText("C-1041");
    await expect(about).not.toContainText("claire.morvan@example.com");
    await shot(page, "07-journal");
    await page.getByLabel("RGPD", { exact: true }).selectOption("RGPD, encore à traiter");
    await expect(page).toHaveURL(/rgpd=a-traiter/);
    await expect(lines.filter({ hasText: "Anonymisé le" })).toHaveCount(0);
    await expect(lines.filter({ hasText: "sera anonymisé le" })).toHaveCount(1);

    // One in error is told before its date.
    const wrong = await send(order("C-1043", { email: "paul@example.com" }));
    age(id, wrong, 26);
    await open("reglages/evenements");
    await expect(page.getByText(/^1 message en erreur sera abandonné le /)).toBeVisible();
    await page.getByRole("link", { name: "Voir ces messages" }).click();
    await expect(page).toHaveURL(/rgpd=bientot/);
    await lines.filter({ hasText: "sera anonymisé le" }).getByRole("button").first().click();
    await expect(page.getByText(/corrigez-le et rejouez-le avant/)).toBeVisible();
    await shot(page, "08-expiring");
    await onPhone(page, "09-expiring-phone");

    // A shorter maximum names the services that it changes.
    await open(SERVICES);
    await maximum.fill("20");
    await button(page, "Enregistrer").click();
    await expect(asked).toContainText(/Boutique en ligne\s: 30 jours aujourd'hui/);
    await expect(asked).toContainText("messages déjà reçus sont concernés");
    await shot(page, "10-above");
    await asked.getByRole("button", { name: "Annuler" }).click();
    expect((await kept()).retention_days).toBe(30);
    await button(page, "Enregistrer").click();
    await asked.getByRole("button", { name: "Réduire leur durée" }).click();
    await expect(page.getByText("Enregistré.")).toBeVisible();
    expect((await kept()).retention_days).toBe(20);

    // One that is gone is not done again, and the screen says why.
    await expect.poll(async () => (await ask<Event>("GET", `/events/${wrong}`)).incoming.retention.done).toBe("anonymised");
    await open(`reglages/evenements/blocages/${wrong}`);
    await expect(page.getByText(/Ce message a été anonymisé\s: il ne peut plus être rejoué\./)).toBeVisible();
    await expect(button(page, "Rejouer")).toHaveAttribute("aria-disabled", "true");
    await shot(page, "11-not-again");
    await page.context().close();
  });

  test("a batch says what it does to the messages in production", async ({ browser }) => {
    test.slow();
    const { claire, copy, production, token } = await norelia();
    const here: Ask = (method, path, body) => claire(copy.id, method, path, body);
    const there: Ask = (method, path, body) => claire(production.id, method, path, body);
    await here("POST", "/environments/batch");
    const { service } = await shopOf(here);
    const close = async (name: string) =>
      (await here<{ number: number }>("POST", "/environments/batch/close", { name })).number;
    const update = `/environments/${copy.id}/update`;
    await there("POST", update, { version: await close("Boutique"), choices: {} });
    type Shown = { update: { ended_at: string | null; failure: string | null } };
    await expect
      .poll(async () => (await there<Shown>("GET", "/environments")).update.ended_at, { timeout: 60_000 })
      .not.toBeNull();
    await there("PUT", `/webhooks/services/${service.id}/secret`, { secret: SECRET });
    const receiver = await there<{ token: string }>("GET", `/webhooks/services/${service.id}/receiver`);
    const body = JSON.stringify(order("C-1042", PORT));
    const signature = createHmac("sha256", SECRET).update(body).digest("hex");
    const address = `${HOME}/api/incoming/webhooks/${receiver.token}`;
    const answer = await fetch(address, { method: "POST", headers: { "x-signature": signature }, body });
    const { event_id: message } = (await answer.json()) as { event_id: string };
    age(production.id, message, 50);

    // A second version has a property that nobody looked at.
    await here("POST", "/environments/batch");
    const text = SHOP.replace("email: {", "mobile: { type: string }\n        email: {");
    const file = await here<{ id: string }>("POST", "/webhooks/contracts", { name: "boutique-2.yaml", text });
    const now = await here<{ version: number }>("GET", `/webhooks/services/${service.id}`);
    const added = { source: { from: "space", contract_id: file.id }, version: now.version };
    await here("POST", `/webhooks/services/${service.id}/versions`, added);
    const page = await pageOf(browser, token);
    await page.goto(`${HOME}/${copy.slug}/${SERVICES}/${service.id}?version=v2`);
    const row = page.getByRole("row").filter({ hasText: "client.mobile" });
    await expect(row).toContainText("Nouvelle, à relire");
    await expect(page.getByText("Nouvelle, à relire")).toHaveCount(1);
    await expect(page.getByText(/Des propriétés n'étaient pas dans v1/)).toBeVisible();
    await shot(page, "12-new-property");

    // Nothing is asked in the copy: the messages are in the production.
    const card = page.getByRole("region", { name: "Durée de conservation des messages" });
    await card.getByLabel(/^Après/).fill("30");
    await button(page, "Enregistrer").click();
    await expect(page.getByRole("link", { name: "Ajouter un service" })).toBeVisible();
    await close("Conservation");
    await page.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
    const told = page.getByRole("region", { name: "Messages déjà reçus" });
    await expect(told).toContainText("1 message déjà reçu est concerné");
    await expect(told).toContainText(/1 message sera anonymisé ou effacé tout de suite/);
    await shot(page, "13-update");
    await page.context().close();
  });
});
