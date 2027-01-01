import { createHash } from "node:crypto";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startProvider } from "./provider.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: agents need to know its address.
const ADDRESS = "127.0.0.1:3162";
const HOME = `http://${ADDRESS}`;
const MCP = `${HOME}/api/v1/mcp`;
const VERIFIER = "a-secret-that-only-the-agent-has-0123456789";

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let provider: Awaited<ReturnType<typeof startProvider>>;
let claude: Awaited<ReturnType<typeof startAgent>>;

test.beforeAll(async () => {
  git = await startGit();
  provider = await startProvider();
  claude = await startAgent();
  stop = await startEmpty("agents", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  provider.stop();
  claude.stop();
});

/** An agent that waits on this machine for the person to come back, as Claude Code does. */
async function startAgent() {
  const server = createServer((_, response) => {
    response.writeHead(200, { "content-type": "text/html" });
    response.end("<title>Claude</title>De retour");
  });
  await new Promise<void>((listening) => server.listen(0, "127.0.0.1", listening));
  const back = `http://127.0.0.1:${(server.address() as AddressInfo).port}/callback`;
  return {
    back,
    /** Introduces itself. Gives where it sends people. */
    async start() {
      const response = await fetch(`${HOME}/api/oauth/register`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ client_name: "Claude", redirect_uris: [back] }),
      });
      const client = ((await response.json()) as { client_id: string }).client_id;
      const challenge = createHash("sha256").update(VERIFIER).digest("base64url");
      const asked = new URLSearchParams({
        response_type: "code",
        client_id: client,
        redirect_uri: back,
        state: "xyz",
        code_challenge: challenge,
        code_challenge_method: "S256",
        resource: MCP,
      });
      return { client, address: `${HOME}/autoriser?${asked}` };
    },
    /** With what it finds in the address once the person is back. */
    async token(page: Page, client: string) {
      await page.waitForURL(`${back}?*`);
      const answer = new URL(page.url()).searchParams;
      expect(answer.get("state")).toBe("xyz");
      const response = await fetch(`${HOME}/api/oauth/token`, {
        method: "POST",
        body: new URLSearchParams({
          grant_type: "authorization_code",
          client_id: client,
          code: answer.get("code")!,
          redirect_uri: back,
          code_verifier: VERIFIER,
        }),
      });
      expect(response.status).toBe(200);
      return ((await response.json()) as { access_token: string }).access_token;
    },
    stop: () => server.close(),
  };
}

const views = (token: string) =>
  fetch(MCP, {
    method: "POST",
    headers: {
      authorization: `Bearer ${token}`,
      "content-type": "application/json",
      accept: "application/json, text/event-stream",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: { name: "list_views", arguments: {} },
    }),
  });

const { norelia, member, pageOf } = copiesOn(HOME, () => git);

test("a person lets an agent in, with one of their access profiles", async ({ page, browser }) => {
  test.slow();
  const all = await norelia();
  const { slug } = all.production;
  const title = (text: string) => page.getByRole("heading", { name: text, exact: true });
  const company = page.getByLabel("Entreprise", { exact: true });
  const profile = page.getByLabel("Profil d'accès", { exact: true });

  await test.step("they sign in, then choose", async () => {
    const { client, address } = await claude.start();
    await page.goto(address);
    await page.getByLabel("E-mail").fill("claire@norelia.test");
    await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
    await page.getByRole("button", { name: "Se connecter" }).click();
    await expect(title("Claude demande l'accès au CRM")).toBeVisible();
    await expect(page.getByText("Votre compte : Claire Morvan.")).toBeVisible();
    await expect(page.getByText("Il reviendra à l'adresse 127.0.0.1")).toBeVisible();
    await expect(page.getByRole("button", { name: "Autoriser" })).toHaveCount(0);
    await company.selectOption("Recette (copie de Norélia)");
    await expect(title("Claude demande l'accès à Recette")).toBeVisible();
    await company.selectOption("Norélia (production)");
    await expect(title("Claude demande l'accès à Norélia")).toBeVisible();

    // None yet: they make one without leaving.
    await expect(profile.locator("option:checked")).toHaveText("Nouveau profil");
    await page.getByRole("button", { name: "Enregistrer et autoriser" }).click();
    await expect(page).toHaveURL(address);
    await page.getByLabel("Nom", { exact: true }).fill("Lecture");
    await page.getByRole("checkbox", { name: "Comptes : créer et modifier" }).uncheck();
    await page.getByRole("button", { name: "Enregistrer et autoriser" }).click();
    const token = await claude.token(page, client);
    const answer = await views(token);
    expect(answer.status).toBe(200);
    expect(await answer.text()).toContain("accounts");

    // In their space, where they cut it off.
    await page.goto(`${HOME}/${slug}/acces-api`);
    await expect(page.getByLabel("Adresse à donner à un agent, comme Claude")).toHaveValue(MCP);
    const row = page.getByRole("table", { name: "Connexions" }).getByRole("row", { name: /Claude/ });
    await expect(row).toContainText("Agent");
    await expect(row).toContainText("Lecture");
    await row.getByRole("button", { name: /Claude/ }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("il faudra connecter l'agent de nouveau");
    await dialog.getByRole("button", { name: "Couper" }).click();
    await expect(row).toContainText("Coupée");
    expect((await views(token)).status).toBe(401);
  });

  await test.step("they refuse", async () => {
    const { address } = await claude.start();
    await page.goto(address);
    await company.selectOption("Norélia (production)");
    await expect(profile.locator("option:checked")).toHaveText("Lecture");
    await expect(page.getByText("Claude pourra :")).toBeVisible();
    await expect(page.getByText("Il ne verra que les fiches que vous voyez.")).toBeVisible();
    await page.getByRole("button", { name: "Refuser" }).click();
    await page.waitForURL(`${claude.back}?*`);
    const answer = new URL(page.url()).searchParams;
    expect(answer.get("error")).toBe("access_denied");
    expect(answer.get("code")).toBeNull();
  });

  await test.step("a wrong request sends nobody anywhere", async () => {
    const { address } = await claude.start();
    const wrong = address.replace("callback", "ailleurs");
    await page.goto(wrong);
    await expect(page.getByRole("alert")).toContainText("Cette demande n'est pas valable.");
    await expect(page).toHaveURL(wrong);
    await expect(page.getByRole("button", { name: "Autoriser" })).toHaveCount(0);
  });

  await test.step("their role does not allow it", async () => {
    await all.claire(all.copy.id, "POST", "/environments/batch");
    const paul = await pageOf(browser, await member(all, "Paul", ["accounts.read"]));
    const { address } = await claude.start();
    await paul.goto(address);
    await expect(paul.getByRole("alert")).toContainText(
      "Votre rôle ne permet pas de connecter un agent à Recette.",
    );
    await expect(paul.getByLabel("Entreprise", { exact: true })).toHaveCount(0);
    await paul.getByRole("button", { name: "Revenir à Claude" }).click();
    await paul.waitForURL(`${claude.back}?error=access_denied*`);
  });

  await test.step("signing in with the service of the company comes back to the request", async () => {
    provider.state.person = { sub: "claire", name: "Claire Morvan", email: "claire@norelia.test" };
    await page.goto(`${HOME}/${slug}/reglages/connexion`);
    await page.getByRole("link", { name: "Ajouter un service" }).click();
    await page.getByRole("radio", { name: "Un autre" }).check();
    await page.getByLabel("Nom sur le bouton").fill("Norélia ID");
    await page.getByLabel("Adresse du service").fill(provider.state.issuer);
    await page.getByLabel("Identifiant client").fill("crm");
    await page.getByLabel("Secret client", { exact: true }).fill("le bon secret");
    await page.getByLabel("Domaines des e-mails").fill("@norelia.test");
    await page.getByRole("button", { name: "Enregistrer et tester" }).click();
    await page.getByRole("button", { name: "Le proposer à tous" }).click();
    await expect(page.getByText("Proposé", { exact: true })).toBeVisible();

    const { address } = await claude.start();
    await page.goto(address);
    await page.getByRole("button", { name: "Ce n'est pas vous ?" }).click();
    await page.getByLabel("E-mail").fill("claire@norelia.test");
    await page.getByLabel("E-mail").press("Tab");
    // The service is not known to be hers yet.
    await expect(title("Première connexion avec Norélia ID")).toBeVisible();
    await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
    await page.getByRole("button", { name: "Relier et entrer" }).click();
    await expect(title("Claude demande l'accès au CRM")).toBeVisible();
    await expect(page).toHaveURL(address);
  });
});
