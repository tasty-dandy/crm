/** A message in error keeps the next ones of the same record: seeing it, then unblocking it. */
import { createHmac } from "node:crypto";
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3159";
const HOME = `http://${ADDRESS}`;
const SECRET = "un secret que seule la boutique connaît";
const expect = base.configure({ timeout: 15_000 });
const METHODS = ["commande.creee", "commande.modifiee", "commande.annulee"];

const SHOP = `openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
${METHODS.map((method) => `  ${method}:
    post:
      requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } }
`).join("")}components:
  schemas:
    Commande:
      type: object
      required: [numero]
      properties:
        numero: { type: string }
        total: {}
`;
const scriptOf = (total: string) => `{
  "name": "Commande " + $.event.numero,
  "number": $.event.numero,
  "total": ${total}
}`;
const WRONG = scriptOf("$.event.total");
const CORRECTED = scriptOf(`parsenumber("" + $.event.total, "fr-FR")`);

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test.describe("messages in error", () => {
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("blockages", ADDRESS, {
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

  async function send(address: string, method: string, numero: string, total: number | string) {
    const body = JSON.stringify({ _type: method, numero, total });
    const signature = createHmac("sha256", SECRET).update(body).digest("hex");
    const headers = { "content-type": "application/json", "x-signature": signature };
    expect((await fetch(address, { method: "POST", headers, body })).status).toBe(200);
  }

  test("seeing what is blocked, then unblocking it", async ({ browser }) => {
    test.slow();
    const all = await norelia();
    const { claire, copy, token } = all;
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    await ask("POST", "/environments/batch");
    await ask("POST", "/schemas/modules", { key: "sales", labels: { fr: "Ventes" }, descriptions: {}, needs: [] });
    const made = { key: "order", labels: { fr: "Commande" }, plurals: { fr: "Commandes" } };
    await ask("POST", "/schemas/modules/sales/objects", made);
    const { id: fields } = await ask<{ id: string }>("PUT", "/schemas/tables/m_sales.order");
    for (const [key, name, type] of [["number", "Numéro", "text"], ["total", "Total", "number"]]) {
      await ask("POST", `/schemas/${fields}/fields`, { key, labels: { fr: name }, type, multiple: false });
    }
    const contract = await ask<{ id: string }>("POST", "/webhooks/contracts", { name: "boutique.yaml", text: SHOP });
    const proof = {
      kind: "hmac", algorithm: "sha256", signed: "body", separator: ".", encoding: "hex",
      header: "X-Signature", prefix: "", timestamp_header: "X-Timestamp",
    };
    const address: string[] = [];
    const saved: { id: string; version: number }[] = [];
    for (const name of ["Boutique de Paris", "Boutique de Lyon"]) {
      const identifiers = Object.fromEntries(
        METHODS.slice(0, 2).map((method) => [method, { expression: "$.numero", shorten: false }]),
      );
      const service = await ask<{ id: string }>("POST", "/webhooks/services", {
        name,
        personal: {},
        exposed: METHODS,
        identifiers,
        source: { from: "space", contract_id: contract.id },
        reception: { method_source: "field", method_name: "_type", proof },
      });
      await ask("PUT", `/webhooks/services/${service.id}/secret`, { secret: SECRET });
      const { token } = await ask<{ token: string }>("GET", `/webhooks/services/${service.id}/receiver`);
      address.push(`${HOME}/api/incoming/webhooks/${token}`);
      for (const method of METHODS) {
        saved.push(
          await ask("POST", "/transactions/sales", {
            service_id: service.id,
            contract_version: "v1",
            method,
            steps: [{ action: "upsert", script: WRONG, table: "m_sales.order", key: ["number"] }],
          }),
        );
      }
    }
    const page = await pageOf(browser, token);
    const over = () =>
      page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

    // Without an identifier, the order is not guaranteed.
    await page.goto(`${HOME}/${copy.slug}/objets/transactions/${saved[2]!.id}`);
    await expect(page.getByRole("main")).toContainText(/l'ordre n'est pas garanti/);
    await expect(page.getByRole("link", { name: "Régler l'identifiant" })).toBeVisible();
    await shot(page, "01-no-identifier");
    await page.goto(`${HOME}/${copy.slug}/objets/transactions/${saved[0]!.id}`);
    await expect(page.getByText("Si une étape échoue, rien n'est enregistré.")).toBeVisible();
    await expect(page.getByText(/l'ordre n'est pas garanti/)).toHaveCount(0);
    const paulToken = await member(all, "Paul", ["schemas.write"]);
    await ask("POST", "/environments/batch/close", { name: "Commandes" });

    const view = `${HOME}/${copy.slug}/reglages/evenements/blocages`;
    await page.goto(view);
    await expect(page.getByText("Aucun blocage", { exact: true })).toBeVisible();
    await expect(page.getByText("Tous les messages reçus ont été traités.")).toBeVisible();
    await shot(page, "02-empty");

    const [paris, lyon] = address as [string, string];
    await send(paris, METHODS[0]!, "C-1042", 120);
    await send(paris, METHODS[1]!, "C-1042", "118,50");
    await send(paris, METHODS[1]!, "C-1042", 125);
    await send(paris, METHODS[0]!, "C-1042", 126);
    await send(paris, METHODS[1]!, "C-1042", 127);
    await send(lyon, METHODS[0]!, "C-2207", "96,00");
    await send(lyon, METHODS[0]!, "C-2208", 41);
    await send(paris, METHODS[2]!, "C-1050", "30,00");
    type Orders = { items: { id: string; name: string; extended: { total: number } }[] };
    const totalOf = async (name: string) =>
      (await ask<Orders>("GET", "/records/sales/order")).items.find((one) => one.name === name)?.extended.total;
    await expect.poll(() => totalOf("Commande C-2208")).toBe(41);

    // The number is seen from the journal.
    await page.goto(`${HOME}/${copy.slug}/reglages/evenements?objet=incoming`);
    const views = page.getByRole("navigation", { name: "Vues des évènements" });
    await expect(views.getByRole("link", { name: "Blocages · 3" })).toBeVisible();
    const waiting = page.getByRole("main").getByRole("listitem").filter({ hasText: /Attend le message/ });
    await expect(waiting).toHaveCount(3);
    await waiting.first().getByRole("button").first().click();
    await expect(waiting.first().getByRole("link", { name: "Voir le blocage" })).toBeVisible();
    await shot(page, "03-journal");
    await views.getByRole("link", { name: /Blocages/ }).click();
    const lines = page.getByRole("table", { name: "Blocages" });
    const line = lines.getByRole("row", { name: /C-1042/ });
    await expect(line).toContainText("Commande");
    await expect(line).toContainText("Boutique de Paris");
    await expect(line).toContainText("commande.modifiee");
    await expect(line).toContainText(/Étape 1 \(.+\)/);
    await expect(line).toContainText("1 min");
    await expect(line).toContainText("3 messages");
    await expect(lines.getByRole("row")).toHaveCount(3);
    await expect(page.getByText("Les autres fiches continuent normalement.")).toBeVisible();
    const apart = page.getByRole("table", { name: "Messages en erreur qui ne bloquent aucune fiche" });
    await expect(apart.getByRole("row", { name: /Sans identifiant/ })).toBeVisible();
    await shot(page, "04-blockages");
    await page.setViewportSize({ width: 375, height: 800 });
    expect(await over()).toBe(0);
    await shot(page, "05-blockages-phone");
    await page.setViewportSize({ width: 1280, height: 900 });

    await page.getByLabel("Chercher un identifiant").fill("2207");
    await expect(lines.getByRole("row")).toHaveCount(2);
    await expect(page).toHaveURL(/recherche=2207/);
    await page.getByLabel("Service").selectOption({ label: "Boutique de Paris" });
    await expect(page.getByText("Aucun blocage ne correspond")).toBeVisible();
    await button(page, "Enlever les filtres").click();
    await expect(line).toBeVisible();
    await page.getByLabel("Objet").selectOption({ label: "Commande" });
    await expect(apart).toHaveCount(0);

    // All the messages of this order, in the order that they came.
    await line.getByRole("link", { name: "C-1042" }).click();
    await expect(page.getByRole("heading", { name: "Commande C-1042 · Boutique de Paris" })).toBeVisible();
    const messages = page.getByRole("table", { name: "Message" }).getByRole("row");
    await expect(messages).toHaveCount(6);
    await expect(messages.nth(1)).toContainText("Traité");
    await expect(messages.nth(2)).toContainText("En erreur");
    await expect(messages.nth(3)).toContainText("Attend le message");
    await expect(page.getByRole("link", { name: "Ouvrir la fiche" })).toBeVisible();
    await shot(page, "06-queue");
    await page.setViewportSize({ width: 375, height: 800 });
    expect(await over()).toBe(0);
    await shot(page, "07-queue-phone");
    await page.setViewportSize({ width: 1280, height: 900 });
    await messages.nth(2).getByRole("link").first().click();
    await expect(page.getByRole("main")).toContainText('"118,50"');
    await page.goBack();

    // Someone else is replaying it: the server says that nothing can be done, and why.
    const queues = /\/events\/blockages\/[0-9a-f-]{36}$/;
    type Shown = { messages: { actions: { off: unknown }[] }[] };
    await page.route(queues, async (route) => {
      const response = await route.fetch();
      const shown = (await response.json()) as Shown;
      for (const action of shown.messages.flatMap(({ actions }) => actions)) {
        action.off = { reason: "message_replaying" };
      }
      await route.fulfill({ response, json: shown });
    });
    await page.reload();
    await expect(page.getByText("Ce message est en train d'être rejoué.")).toBeVisible();
    for (const name of ["Rejouer", "Abandonner"]) {
      await expect(button(page, name)).toHaveAttribute("aria-disabled", "true");
    }
    await shot(page, "08-refused");
    await page.unroute(queues);
    await page.reload();

    // Nothing is corrected yet.
    await button(page, "Rejouer").click();
    await expect(page.getByText(/Le message .+ est encore en erreur\./)).toBeVisible();

    await ask("POST", "/environments/batch");
    for (const { id } of [saved[1]!, saved[3]!]) {
      const steps = [{ action: "upsert", script: CORRECTED, table: "m_sales.order", key: ["number"] }];
      await ask("PUT", `/transactions/sales/${id}`, { version: 1, steps });
    }
    // Asked for while the settings change, it waits: nothing else can be asked for meanwhile.
    await page.reload();
    await button(page, "Rejouer").click();
    await expect(page.getByText(/Rejeu en cours… Les réglages sont en cours de modification/)).toBeVisible();
    await expect(button(page, "Rejouer")).toHaveCount(0);
    await shot(page, "08-replaying");
    await ask("POST", "/environments/batch/close", { name: "Totaux à virgule" });
    await expect(
      page.getByText(/Le message .+ est traité\. Les 3 messages en attente ont suivi, dans l'ordre\./),
    ).toBeVisible();
    await expect(messages.filter({ hasText: "Traité" })).toHaveCount(5);
    expect(await totalOf("Commande C-1042")).toBe(127);
    await expect(views.getByRole("link", { name: "Blocages · 2" })).toBeVisible();
    await shot(page, "08-replayed-after");

    // The next one in error stops the queue.
    await send(paris, METHODS[0]!, "C-1060", "12,00");
    await send(paris, METHODS[0]!, "C-1060", "13,00");
    await send(paris, METHODS[1]!, "C-1060", 14);
    const blocked = async () => JSON.stringify(await ask<object>("GET", "/events/blockages"));
    await expect.poll(blocked).toContain("C-1060");
    await page.goto(view);
    await lines.getByRole("link", { name: "C-1060" }).click();
    await expect(messages).toHaveCount(4);
    await button(page, "Abandonner").click();
    const dialog = page.getByRole("dialog", { name: /Abandonner le message .+/ });
    await expect(dialog).toContainText("Les 2 messages en attente passeront ensuite, dans l'ordre.");
    await shot(page, "09-abandon");
    await dialog.getByRole("button", { name: "Annuler" }).click();
    await button(page, "Abandonner").click();
    await dialog.getByRole("button", { name: "Abandonner" }).click();
    await expect(
      page.getByText(/Le message .+ est abandonné\. Celui .+ est en erreur\s: 1 message attend\./),
    ).toBeVisible();
    await expect(messages.nth(1)).toContainText(/Abandonné/);
    await expect(messages.nth(1)).toContainText(/, par Claire/);
    await shot(page, "10-abandoned");

    // Several at once: what was corrected is done, the rest is not.
    await page.goto(view);
    await page.getByLabel("Tout choisir").check();
    await button(page, "Rejouer la sélection (3)").click();
    await expect(
      page.getByText(/1 message rejoué est traité\. 2 sont encore en erreur\./),
    ).toBeVisible();
    await shot(page, "11-several");
    await expect(lines.getByRole("row", { name: /C-2207/ })).toHaveCount(0);
    await expect(views.getByRole("link", { name: "Blocages · 2" })).toBeVisible();

    // Who is not an administrator has nothing of it.
    const paul = await pageOf(browser, paulToken);
    await paul.goto(view);
    await expect(paul.getByRole("main")).toBeVisible();
    await expect(paul.getByRole("link", { name: /C-1060/ })).toHaveCount(0);
    await expect(paul.getByRole("link", { name: /Blocages/ })).toHaveCount(0);
    await paul.context().close();
    await page.context().close();
  });
});
