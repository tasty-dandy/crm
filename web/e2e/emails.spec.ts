import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3189";
const SITE = `http://${ADDRESS}`;
const KEY = "la-bonne-cle";

interface Email {
  to: string;
  subject: string;
  html: string;
}

/** Stands in for Listmonk: keeps what the CRM sends. */
async function startListmonk() {
  const templates: object[] = [];
  const emails: Email[] = [];
  const state = { address: "", fails: false, emails };
  const server = createServer((request, response) => {
    const answer = (status: number, data: unknown) => {
      response.writeHead(status, { "content-type": "application/json" });
      response.end(JSON.stringify({ data }));
    };
    let sent = "";
    request.on("data", (chunk) => (sent += chunk));
    request.on("end", () => {
      if (request.headers.authorization !== `token crm:${KEY}`) return answer(403, null);
      if (state.fails) return answer(500, null);
      const body = sent ? JSON.parse(sent) : {};
      if (request.url === "/api/tx") {
        emails.push({ to: body.subscriber_emails[0], ...body.data });
        return answer(200, true);
      }
      if (request.method === "POST") templates.push({ ...body, id: 3 });
      return answer(200, request.method === "GET" ? templates : templates[0]);
    });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  state.address = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return Object.assign(state, { stop: () => server.close() });
}

let stop: () => Promise<void>;
let listmonk: Awaited<ReturnType<typeof startListmonk>>;

test.beforeAll(async () => {
  listmonk = await startListmonk();
  stop = await startEmpty("emails", ADDRESS, {
    CRM_PUBLIC_URL: SITE,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(async () => {
  listmonk.stop();
  await stop();
});

async function call(token: string, tenant: string, method: string, path: string, data: unknown) {
  const response = await fetch(`${SITE}/api${path}`, {
    method,
    headers: {
      "content-type": "application/json",
      ...(token && { authorization: `Bearer ${token}` }),
      ...(tenant && { "x-tenant-id": tenant }),
    },
    body: JSON.stringify(data),
  });
  expect(response.ok, `${method} ${path}`).toBe(true);
  return response.json();
}

/** The last e-mail to someone, once it has arrived, and its link. */
async function received(to: string, subject: string) {
  const last = () => listmonk.emails.findLast((email) => email.to === to);
  await expect.poll(() => last()?.subject, { timeout: 15_000 }).toBe(subject);
  const { html } = last()!;
  return { html, link: /href="([^"]*)"/.exec(html)![1]! };
}

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("the CRM sends its e-mails, in the words of each company", async ({ page, browser }) => {
  test.setTimeout(120_000);
  const gaelle = { name: "Gaëlle Bertin", email: "gaelle@crm.test", password: PASSWORD };
  const { token } = await call("", "", "POST", "/auth/setup", gaelle);
  const made = await call(token, "", "POST", "/auth/customers", { name: "Norélia" });
  const customer_id = made.customers[0].id;
  const servers = await fetch(`${SITE}/api/auth/servers`, {
    headers: { authorization: `Bearer ${token}` },
  });
  const server_id = (await servers.json())[0].id;
  await call(token, "", "PUT", `/auth/customers/${customer_id}/resources`, {
    server_id,
    max_tenants: 3,
    max_bytes: 10 * 1024 ** 3,
  });
  const company = { customer_id, name: "Norélia", slug: null, culture: "fr-FR" };
  await call(token, "", "POST", "/auth/tenants", company);

  await page.goto(`${SITE}/administration/e-mails`);
  await expect(page.getByText("Contactez le support du CRM")).toBeVisible();
  await page.getByLabel("E-mail").fill(gaelle.email);
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();

  // Listmonk is tried before anything is kept.
  await expect(page.getByText("Listmonk n'est pas encore relié")).toBeVisible();
  await page.getByLabel("Adresse de Listmonk").fill(listmonk.address);
  await page.getByLabel("Utilisateur de l'API").fill("crm");
  await page.getByLabel("Clé", { exact: true }).fill("une-autre");
  await page.getByLabel("Adresse de l'expéditeur").fill("ne-pas-repondre@crm.test");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText("Le service refuse la clé d'accès.")).toBeVisible();
  await expect(page.getByText("Rien n'a été enregistré.")).toBeVisible();
  await page.getByLabel("Clé", { exact: true }).fill(KEY);
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText("Le CRM envoie des e-mails.")).toBeVisible();
  await expect(page.getByLabel("Nouvelle clé")).toHaveValue("");
  await page.getByRole("button", { name: "M'envoyer un e-mail d'essai" }).click();
  await expect(page.getByText(`Un e-mail d'essai est parti à ${gaelle.email}.`)).toBeVisible();
  await expect(page.getByText("Dernier essai réussi")).toBeVisible();
  await received(gaelle.email, "E-mail d'essai du CRM");

  // The company writes its own text, and sees the e-mail as it will be.
  await page.goto(`${SITE}/norelia/reglages`);
  await page.getByRole("link", { name: "E-mails" }).click();
  await expect(row(page, "À une personne que vous invitez")).toContainText("Texte du CRM");
  await page.getByRole("link", { name: "Invitation", exact: true }).click();
  await page.getByLabel("Objet").fill("Bienvenue chez {Société}");
  const text = page.getByLabel("Texte", { exact: true });
  await text.fill("Bonjour,\n\nvous attend.");
  await text.evaluate((area: HTMLTextAreaElement) => area.setSelectionRange(10, 10));
  await page.getByRole("button", { name: "Qui invite" }).click();
  await expect(text).toHaveValue("Bonjour,\n\n{Qui invite}vous attend.");
  await expect(text).toBeFocused();
  await page.keyboard.type(" ");
  await expect(text).toHaveValue("Bonjour,\n\n{Qui invite} vous attend.");
  const preview = page.getByRole("region", { name: "Aperçu" });
  await expect(preview).toContainText("Bienvenue chez Norélia");
  await expect(preview).toContainText("Gaëlle Bertin vous attend.");
  await expect(preview).toContainText("Ce lien sert une fois");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("button", { name: "Revenir au texte du CRM" })).toBeVisible();
  await page.getByRole("link", { name: "E-mails" }).first().click();
  await expect(row(page, "À une personne que vous invitez")).toContainText(
    "Personnalisé en français",
  );
  await page.getByRole("link", { name: "Apparence" }).click();
  await page.getByLabel("Couleur", { exact: true }).fill("#1b7a43");
  await page.getByLabel("Choisir un logo").setInputFiles({
    name: "logo.png",
    mimeType: "image/png",
    buffer: Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
      "base64",
    ),
  });
  await expect(preview.getByRole("img", { name: "Norélia" })).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("button", { name: "Enregistré" })).toBeVisible();

  // An invitation that leaves, then one that does not.
  await page.getByRole("link", { name: "Membres" }).click();
  const invite = async (email: string) => {
    await page.getByRole("button", { name: "Inviter une personne" }).click();
    await page.getByLabel("E-mail").fill(email);
    await page.getByRole("button", { name: "Envoyer l'invitation", exact: true }).click();
  };
  await invite("paul@norelia.test");
  await expect(row(page, "paul@norelia.test")).toContainText("Invitation envoyée");
  const invitation = await received("paul@norelia.test", "Bienvenue chez Norélia");
  expect(invitation.html).toContain("#1b7a43");
  expect(invitation.html).toContain(`${SITE}/api/auth/email-logo/`);
  listmonk.fails = true;
  await invite("zoe@norelia.test");
  await expect(row(page, "zoe@norelia.test")).toContainText("L'e-mail n'est pas parti.");
  await page.getByRole("button", { name: "Remettre moi-même un lien à zoe@norelia.test" }).click();
  await expect(page.getByLabel("Lien d'invitation")).toHaveValue(/invitation#inv_/);
  await expect(row(page, "zoe@norelia.test")).not.toContainText("n'est pas parti");
  listmonk.fails = false;

  const context = await browser.newContext();
  const paul = await context.newPage();
  await paul.goto(invitation.link);
  await paul.getByLabel("Votre nom").fill("Paul Renaud");
  await paul.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await paul.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(paul.getByRole("button", { name: "Se déconnecter" })).toBeVisible();
  await paul.getByRole("button", { name: "Se déconnecter" }).click();

  // He forgets his password.
  await paul.goto(`${SITE}/norelia`);
  await paul.getByRole("link", { name: "Mot de passe oublié ?" }).click();
  await expect(paul.getByRole("heading", { name: "Mot de passe oublié" })).toBeVisible();
  await paul.getByLabel("E-mail").fill("paul@norelia.test");
  await paul.getByRole("button", { name: "Recevoir un lien" }).click();
  await expect(
    paul.getByText("Si un accès existe pour paul@norelia.test, un e-mail vient de partir."),
  ).toBeVisible();
  const { html, link } = await received(
    "paul@norelia.test",
    "Choisissez un nouveau mot de passe",
  );
  expect(html).toContain("Envoyé par le CRM pour Norélia.");
  await paul.goto(link);
  await expect(paul.getByText("Pour paul@norelia.test")).toBeVisible();
  await paul.getByLabel("Choisissez un mot de passe").fill("un tout autre mot de passe");
  await paul.getByRole("button", { name: "Enregistrer et me connecter" }).click();
  await expect(paul.getByRole("button", { name: "Se déconnecter" })).toBeVisible();
  await paul.goto("about:blank");
  await paul.goto(link);
  await expect(paul.getByText("Ce lien ne sert plus.")).toBeVisible();
  await expect(paul.getByRole("button", { name: "Recevoir un nouveau lien" })).toBeVisible();
  await context.close();
});
