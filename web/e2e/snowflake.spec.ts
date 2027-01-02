import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3191";
const SITE = `http://${ADDRESS}`;
const GAELLE = "gaelle@crm.test";

const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

/** Stands in for Snowflake, that does not know the CRM at first. */
async function startSnowflake() {
  const state = { address: "", open: false, done: [] as string[] };
  const server = createServer((request, response) => {
    let sent = "";
    request.on("data", (chunk) => (sent += chunk));
    request.on("end", () => {
      response.writeHead(state.open ? 200 : 401, { "content-type": "application/json" });
      if (state.open) state.done.push(JSON.parse(sent).statement);
      response.end(JSON.stringify(state.open ? {} : { message: "JWT token is invalid." }));
    });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  state.address = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return Object.assign(state, { stop: () => server.close() });
}

/** A company that Gaëlle administers. */
async function company() {
  let token = "";
  const call = async (method: string, path: string, data?: unknown) => {
    const response = await fetch(`${SITE}/api/auth${path}`, {
      method,
      headers: {
        "content-type": "application/json",
        ...(token && { authorization: `Bearer ${token}` }),
      },
      ...(data !== undefined && { body: JSON.stringify(data) }),
    });
    const text = await response.text();
    expect(response.ok, `${method} ${path} ${text}`).toBe(true);
    return JSON.parse(text);
  };
  const gaelle = { name: "Gaëlle Bertin", email: GAELLE, password: PASSWORD };
  ({ token } = await call("POST", "/setup", gaelle));
  const made = await call("POST", "/customers", { name: "Norélia" });
  const customer_id = made.customers[0].id;
  const [{ id: server_id }] = await call("GET", "/servers");
  const resources = { server_id, max_tenants: 3, max_bytes: 10 * 1024 ** 3 };
  await call("PUT", `/customers/${customer_id}/resources`, resources);
  await call("POST", "/tenants", { customer_id, name: "Norélia", slug: null, culture: "fr-FR" });
  const ready = async () => (await call("GET", "/me")).tenants.length;
  await expect.poll(ready, { timeout: 20_000 }).toBe(1);
}

let stop: () => Promise<void>;
let snowflake: Awaited<ReturnType<typeof startSnowflake>>;

test.beforeAll(async () => {
  snowflake = await startSnowflake();
  stop = await startEmpty("snowflake", ADDRESS, {
    CRM_PUBLIC_URL: SITE,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(async () => {
  snowflake.stop();
  await stop();
});

test("an administrator has the data sent to Snowflake", async ({ page }) => {
  test.slow();
  await company();
  await page.goto(`${SITE}/norelia/reglages/donnees-rapports`);
  await page.getByLabel("E-mail").fill(GAELLE);
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
  const section = page.getByRole("region", { name: "Envoi vers Snowflake" });
  const save = section.getByRole("button", { name: "Enregistrer", exact: true });

  await section.getByLabel("Compte Snowflake").fill("https://example.com");
  await save.click();
  await expect(section.getByText("Indiquez le nom du compte")).toBeVisible();
  await section.getByLabel("Compte Snowflake").fill(snowflake.address);
  await section.getByLabel("Chaque nuit à").selectOption("04:00");
  await save.click();

  // Nothing goes before its administrator ran the script.
  await expect(section.getByText("Il reste à ouvrir l'accès dans Snowflake")).toBeVisible();
  await expect(section.getByLabel("Script à exécuter dans Snowflake")).toHaveValue(
    /CREATE USER IF NOT EXISTS CRM_SENDER[^]*RSA_PUBLIC_KEY = 'MII/,
  );
  await expect(section.getByRole("button", { name: "Envoyer maintenant" })).toBeHidden();
  await shot(page, "snowflake-script");
  await section.getByRole("button", { name: "Tester la connexion" }).click();
  await expect(section.getByText("Snowflake refuse l'accès au CRM.")).toBeVisible();
  snowflake.open = true;
  await section.getByRole("button", { name: "Tester la connexion" }).click();
  await expect(section.getByText("La connexion marche.")).toBeVisible();
  await expect(section.getByText("Le premier envoi partira à 04:00.")).toBeVisible();

  await section.getByRole("button", { name: "Envoyer maintenant" }).click();
  await expect(section.getByText(/Dernier envoi/)).toBeVisible({ timeout: 20_000 });
  await shot(page, "snowflake-sent");
  await page.setViewportSize({ width: 390, height: 844 });
  await shot(page, "snowflake-phone");

  await section.getByRole("button", { name: "Arrêter l'envoi" }).click();
  const stopping = page.getByRole("dialog", { name: "Arrêter l'envoi vers Snowflake ?" });
  await stopping.getByRole("button", { name: "Arrêter l'envoi" }).click();
  await expect(stopping).toBeHidden();
  await expect(section.getByLabel("Compte Snowflake")).toHaveValue("");
});
