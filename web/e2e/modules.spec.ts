import { type Browser, expect as base, type Page } from "@playwright/test";
import { expect, nameIt, PASSWORD, test } from "./company.ts";
import { startGit } from "./git.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3112";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("modules", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

async function call<T>(token: string, tenant: string, method: string, path: string, body?: unknown) {
  const response = await fetch(`${HOME}/api${path}`, {
    method,
    headers: {
      "content-type": "application/json",
      ...(token && { authorization: `Bearer ${token}` }),
      ...(tenant && { "x-tenant": tenant }),
    },
    ...(body !== undefined && { body: JSON.stringify(body) }),
  });
  const text = await response.text();
  base(response.ok, `${method} ${path} : ${text}`).toBe(true);
  return (text ? JSON.parse(text) : undefined) as T;
}

interface Tenant {
  id: string;
  name: string;
  slug: string;
}
interface Environment extends Tenant {
  open: boolean;
}

/** Claire administers Norélia, and its copy « Recette ». */
async function norelia() {
  const account = { name: "Claire Morvan", email: "claire@norelia.test", password: PASSWORD };
  const { token } = await call<{ token: string }>("", "", "POST", "/auth/setup", account);
  const claire = <T>(tenant: string, method: string, path: string, body?: unknown) =>
    call<T>(token, tenant, method, path, body);
  type Profile = { customers: { id: string }[]; tenants: Tenant[] };
  const { customers } = await claire<Profile>("", "POST", "/auth/customers", { name: "Norélia" });
  const customer = customers[0]!.id;
  const [server] = await claire<{ id: string }[]>("", "GET", "/auth/servers");
  await claire("", "PUT", `/auth/customers/${customer}/resources`, {
    server_id: server!.id,
    limits: null,
    copies: { servers: [server!.id], limits: null },
  });
  await claire("", "POST", "/auth/tenants", { customer_id: customer, name: "Norélia" });
  let company: Tenant | undefined;
  await base
    .poll(async () => {
      company = (await claire<Profile>("", "GET", "/auth/me")).tenants[0];
      return Boolean(company);
    }, SLOW)
    .toBe(true);
  const { id } = company!;
  const repository = { url: git.state.address, username: null, key: git.state.writer };
  await claire(id, "PUT", "/environments/repository", repository);
  const copied = { name: "Recette", source_id: id, server_id: server!.id };
  await claire(id, "POST", "/environments", copied);
  let copy: Environment | undefined;
  await base
    .poll(
      async () => {
        type Shown = { environments: Environment[] };
        const { environments } = await claire<Shown>(id, "GET", "/environments");
        copy = environments.find(({ name }) => name === "Recette");
        return copy?.open;
      },
      { timeout: 60_000 },
    )
    .toBe(true);
  return { token, claire, production: company!, copy: copy! };
}
type Norelia = Awaited<ReturnType<typeof norelia>>;

/** Someone invited in the copy, with these permissions. */
async function member({ claire, copy }: Norelia, name: string, permissions: string[]) {
  const role = await claire<{ id: string }>(copy.id, "POST", "/roles", {
    name: `Rôle de ${name}`,
    permissions,
  });
  const profile = await claire<{ id: string }>(copy.id, "POST", "/profiles", {
    name: `Profil de ${name}`,
    role_id: role.id,
  });
  const invitation = await claire<{ token: string }>(copy.id, "POST", "/users/invitations", {
    email: `${name.toLowerCase()}@norelia.test`,
    profile_id: profile.id,
  });
  const answer = { token: invitation.token, password: PASSWORD, name };
  return (await call<{ token: string }>("", "", "POST", "/auth/invitation", answer)).token;
}

/** A page of this person, already signed in. */
async function pageOf(browser: Browser, token: string): Promise<Page> {
  const page = await browser.newPage();
  await page.addInitScript((session) => localStorage.setItem("crm.session", session), token);
  return page;
}

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const box = (page: Page, name: string) =>
  gridOf(page).getByRole("checkbox", { name, exact: true });
const moduleChoice = (page: Page) => page.getByRole("combobox", { name: "Module", exact: true });

test("a role makes modules in a copy, and an administrator puts them in production", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, copy, production } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const hugo = await member(all, "Hugo", ["schemas.create_modules"]);
  const ines = await member(all, "Inès", ["accounts.read"]);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Rôles" });
  const recette = `${HOME}/${copy.slug}`;

  // Without a batch, the screen offers to open one.
  const page = await pageOf(browser, hugo);
  await page.goto(`${recette}/objets`);
  await expect(moduleChoice(page)).toBeVisible(SLOW);
  await expect(moduleChoice(page).getByRole("option")).toHaveText([
    "Module de base",
    "＋ Nouveau module",
  ]);
  await moduleChoice(page).selectOption("＋ Nouveau module");
  await shows(page, "Nouveau module");
  await expect(gridOf(page).getByText("commencez à modifier les réglages")).toBeVisible();
  await expect(button(page, "Créer le module")).toHaveCount(0);
  await button(page, "Modifier les réglages").click();

  // Nothing is ticked, not even the base module. The key is shown before.
  await expect(button(page, "Créer le module")).toBeVisible(SLOW);
  await expect(gridOf(page).getByText("Environnement de test « Recette »")).toBeVisible();
  const base = box(page, "Module de base");
  await expect(base).not.toBeChecked();
  await expect(gridOf(page).getByText("Comptes, Contacts", { exact: true })).toBeVisible();
  await nameIt(page, "Affaires", "Accounts");
  await expect(gridOf(page).getByText("accounts", { exact: true })).toBeVisible();
  await button(page, "Créer le module").click();
  await expect(gridOf(page).getByText("La clé « accounts » est réservée au CRM.")).toBeVisible();
  await nameIt(page, "Devis", "Quotes");
  await button(page, "Créer le module").click();
  await shows(page, "Devis");
  await expect(gridOf(page).getByText("Le module est créé.")).toBeVisible();
  await expect(page).toHaveURL(`${recette}/objets/nos-modules/quotes`);
  await expect(moduleChoice(page).locator("option:checked")).toHaveText("Devis");
  await expect(page.getByText("Ce module n'a pas encore d'objet.")).toBeVisible();
  await expect(gridOf(page).getByText("Module de Norélia", { exact: true })).toBeVisible();
  await expect(gridOf(page).getByText("Aucun module", { exact: true })).toBeVisible();

  // Another one, that needs both.
  await moduleChoice(page).selectOption("＋ Nouveau module");
  await shows(page, "Nouveau module");
  await nameIt(page, "Opportunités", "Quotes");
  await box(page, "Devis").check();
  await box(page, "Module de base").check();
  await button(page, "Créer le module").click();
  await expect(
    gridOf(page).getByText("La clé « quotes » est déjà celle du module « Devis »."),
  ).toBeVisible();
  await nameIt(page, "Opportunités", "Opportunities");
  await expect(gridOf(page).getByText("La clé « quotes » est déjà")).toHaveCount(0);
  await button(page, "Créer le module").click();
  await shows(page, "Opportunités");
  await expect(box(page, "Devis")).toBeChecked();
  await expect(box(page, "Module de base")).toBeChecked();

  // The first one cannot need it in return.
  await moduleChoice(page).selectOption("Devis");
  await shows(page, "Devis");
  const refused = box(page, "Opportunités");
  await expect(refused).toBeDisabled();
  await expect(refused).toHaveAccessibleDescription(
    /« Opportunités » a déjà besoin de « Devis »\. Deux modules ne peuvent pas avoir besoin l'un de l'autre\./,
  );
  await gridOf(page).getByLabel("Description", { exact: true }).fill("Ce que l'on propose.");
  await button(page, "Enregistrer").click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await button(page, "Opportunités").click();
  await shows(page, "Opportunités");

  // Hugo ends the batch, and goes no further.
  await page.getByRole("link", { name: "Voir les changements", exact: true }).click();
  await expect(page).toHaveURL(`${recette}/changements`);
  await expect(page.getByText("Module : Devis", { exact: true })).toBeVisible();
  await expect(page.getByText("Module : Opportunités", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Abandonner", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "J'ai fini de modifier", exact: true }).click();
  await page.getByRole("dialog").getByRole("textbox").fill("Premiers modules");
  await page.getByRole("button", { name: "Enregistrer la version", exact: true }).click();
  await expect(page.getByText("Un administrateur applique ensuite")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("link", { name: /production/i })).toHaveCount(0);
  await page.close();

  // Without the right, everything is only read.
  const reader = await pageOf(browser, ines);
  await reader.goto(`${recette}/objets/nos-modules/opportunities`);
  await shows(reader, "Opportunités");
  await expect(moduleChoice(reader).getByRole("option")).toHaveText([
    "Module de base",
    "Devis",
    "Opportunités",
  ]);
  await expect(gridOf(reader).getByText("Lecture seule.")).toBeVisible();
  await expect(gridOf(reader).getByRole("textbox")).toHaveCount(0);
  await expect(gridOf(reader).getByRole("checkbox")).toHaveCount(0);
  await button(reader, "Devis").click();
  await shows(reader, "Devis");
  await reader.goto(`${recette}/changements`);
  await expect(reader.getByText("Cette page n'existe pas", { exact: true })).toBeVisible();
  await reader.close();

  // Both are in production once Claire puts them there.
  const admin = await pageOf(browser, all.token);
  await admin.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(admin.getByText("Module : Opportunités", { exact: true })).toBeVisible();
  await admin.getByRole("button", { name: "Mettre en production", exact: true }).click();
  await expect(admin.getByRole("button", { name: "Mettre en production", exact: true })).toHaveCount(
    0,
    { timeout: 60_000 },
  );
  await admin.goto(`${HOME}/${production.slug}/objets/nos-modules/quotes`);
  await shows(admin, "Devis");
  await expect(
    gridOf(admin).getByText("Un module se crée et se change dans un environnement de test"),
  ).toBeVisible();
  await expect(gridOf(admin).getByRole("textbox")).toHaveCount(0);
  await gridOf(admin).getByRole("link", { name: "Voir les environnements", exact: true }).click();
  await expect(admin.getByRole("heading", { name: "Dépôt git", exact: true })).toBeVisible();
  await admin.close();
});
