import type { Page } from "@playwright/test";
import type { CustomerAccount } from "../src/api/types/CustomerAccount.ts";
import type { CustomerUse } from "../src/api/types/CustomerUse.ts";
import type { Profile } from "../src/api/types/Profile.ts";
import { expect, PASSWORD, psql, test } from "./company.ts";
import { DATABASE_URL } from "./environment.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own, just started: it measures the databases now and then, and
// would find them small.
const ADDRESS = "127.0.0.1:3107";
let stop: () => void;

test.beforeAll(async () => {
  stop = await startEmpty("space", ADDRESS);
});

test.afterAll(() => stop());

async function call<T>(token: string, method: string, path: string, data?: unknown, tenant = "") {
  const response = await fetch(`http://${ADDRESS}/api${path}`, {
    method,
    headers: {
      "content-type": "application/json",
      ...(token && { authorization: `Bearer ${token}` }),
      ...(tenant && { "x-tenant": tenant }),
    },
    ...(data === undefined ? {} : { body: JSON.stringify(data) }),
  });
  const text = await response.text();
  expect(response.ok, `${method} ${path} : ${text}`).toBe(true);
  return (text ? JSON.parse(text) : undefined) as T;
}

const GO = 1e9;
const database = Object.assign(new URL(DATABASE_URL), { pathname: "/crm_e2e_space" }).href;

/** As if the companies had grown that much. */
const grow = (go: number) =>
  psql(
    database,
    `INSERT INTO system.tenant_sizes SELECT id, ${go * GO}, now() FROM system.tenants
     ON CONFLICT (tenant_id) DO UPDATE SET bytes = excluded.bytes`,
  );

async function open(page: Page, token: string, path: string) {
  await page.addInitScript((token) => localStorage.setItem("crm.session", token), token);
  await page.goto(`http://${ADDRESS}${path}`);
}

test("a company whose space fills up", async ({ page, browser }) => {
  const someone = (name: string, email: string) => ({ name, email, password: PASSWORD });
  type Session = Profile & { token: string };
  const gaelle = await call<Session>(
    "",
    "POST",
    "/auth/setup",
    someone("Gaëlle Bertin", "gaelle@crm.test"),
  );
  const claire = await call<Session>(
    "",
    "POST",
    "/auth/sign-up",
    someone("Claire Morvan", "claire@norelia.test"),
  );
  let profile = await call<Profile>(claire.token, "POST", "/auth/customers", {
    name: "Groupe Norélia",
  });
  const customer = profile.customers![0]!.id;
  const [main] = await call<{ id: string }[]>(gaelle.token, "GET", "/auth/servers");
  const give = (space_gb: number) =>
    call(gaelle.token, "PUT", `/auth/customers/${customer}/resources`, {
      server_id: main!.id,
      limits: { tenants: 3, space_gb },
    });
  await give(50);
  await call(claire.token, "POST", "/auth/tenants", { name: "Norélia", customer_id: customer });
  await expect(async () => {
    profile = await call<Profile>(claire.token, "GET", "/auth/me");
    expect(profile.tenants).toHaveLength(1);
  }).toPass();
  const tenant = profile.tenants[0]!.id;
  const inside = <T = { id: string }>(method: string, path: string, data?: unknown) =>
    call<T>(claire.token, method, path, data, tenant);
  const account = await inside("POST", "/accounts", { name: "Atelier Brun", status: "prospect" });
  const contact = await inside("POST", "/contacts", { contact: { last_name: "Lenoir" } });
  const [type] = await inside<{ key: string }[]>("GET", "/contacts/email-types");
  await inside("POST", `/contacts/${contact.id}/emails`, {
    kind: type!.key,
    value: "hugo@lenoir.test",
  });

  // 85 %: a warning for whoever can ask for more.
  grow(43);
  await open(page, claire.token, `/norelia/comptes/${account.id}/modifier`);
  const note = page.locator("main > .banner");
  await expect(note).toContainText(
    /L'espace est bientôt plein\. 43\sGo utilisés sur 50\sGo\. Demandez plus d'espace/,
  );
  await page.getByLabel("Nom", { exact: true }).fill("Atelier Brun et fils");

  // 110 %, while something is being typed.
  grow(55);
  const save = page.getByRole("button", { name: "Enregistrer" });
  await save.click();
  await expect(page.getByText(/Vous pouvez encore consulter et supprimer/)).toBeVisible();
  await expect(note).toContainText("La saisie est bloquée.");
  await expect(save).toHaveAttribute("aria-disabled", "true");
  await expect(save).toHaveAccessibleDescription(/La saisie est bloquée/);

  // More space: nothing typed was lost, and it can be saved.
  await give(100);
  grow(55);
  await page.evaluate(() => window.dispatchEvent(new Event("visibilitychange")));
  await expect(note).toHaveCount(0);
  await save.click();
  await expect(page.getByRole("heading", { name: "Atelier Brun et fils" })).toBeVisible();

  // Blocked again: reading and removing go on.
  await give(50);
  grow(55);
  await page.reload();
  await expect(note).toContainText("La saisie est bloquée.");
  for (const name of ["Archiver", "Modifier", "Passer en client"]) {
    await expect(page.getByRole("button", { name, exact: true })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
  }
  await page.goto(`http://${ADDRESS}/norelia/contacts/${contact.id}`);
  await expect(page.getByRole("button", { name: "Modifier hugo@lenoir.test" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await page.getByRole("button", { name: "Retirer hugo@lenoir.test" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Retirer" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Retirer hugo@lenoir.test" })).toHaveCount(0);

  // Looking at these two pages measures the databases: only the answers are changed.
  const levels: [number, CustomerUse["level"], RegExp][] = [
    [43, "soon_full", /Demandez plus d'espace avant/],
    [50, "full", /À 55\sGo, plus personne ne pourra enregistrer/],
    [55, "blocked", /jusqu'à ce qu'un administrateur du CRM ajoute de l'espace/],
  ];
  const create = page.getByRole("button", { name: "Créer une entreprise" });
  for (const [go, level, help] of levels) {
    await page.route("**/api/auth/customers/*/use", (route) =>
      route.fulfill({
        json: {
          used: go * GO,
          level,
          tenants: [{ id: tenant, used: go * GO }],
          copies: { count: 0, used: 0, level: null },
        } satisfies CustomerUse,
      }),
    );
    await page.goto(`http://${ADDRESS}/?choix`);
    await expect(note.or(page.locator("main .banner"))).toContainText(help);
    await expect(page.getByText(new RegExp(`^${go}\\sGo sur 50\\sGo$`))).toBeVisible();
    await expect(page.getByRole("link", { name: "Norélia" })).toContainText(`${go}`);
    await expect(create).toHaveCount(level === "soon_full" ? 1 : 0);
    await page.unrouteAll();
  }

  const crm = await (await browser.newContext({ locale: "fr-FR" })).newPage();
  await crm.route("**/api/auth/customers", async (route) => {
    const [one] = (await (await route.fetch()).json()) as [CustomerAccount];
    const all = levels.map(([go, space_level], id) => ({
      ...one,
      id: `${id}`,
      name: `Compte ${go}`,
      used: go * GO,
      space_level,
    }));
    await route.fulfill({ json: all });
  });
  await open(crm, gaelle.token, "/administration/comptes-clients");
  const rows = crm.getByRole("main").getByRole("listitem");
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(0)).toContainText("Bientôt plein");
  await expect(rows.nth(0).getByRole("link", { name: "Modifier Compte 43" })).toBeVisible();
  await expect(rows.nth(1)).toContainText("Espace plein");
  await expect(rows.nth(2)).toContainText("Saisie bloquée");
  await rows.nth(2).getByRole("link", { name: "Ajouter de l'espace à Compte 55" }).click();
  await expect(crm).toHaveURL(/comptes-clients\/2$/);
  await crm.context().close();
});
