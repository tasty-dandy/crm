import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { type APIRequestContext, expect, type Page, test as base } from "@playwright/test";
import { DATABASE_URL, PROGRAM } from "./environment.ts";

export const PASSWORD = "un mot de passe solide";

function crm(...args: string[]): string {
  const env = { ...process.env, DATABASE_URL, RUST_LOG: "warn" };
  return execFileSync(PROGRAM, args, { env, encoding: "utf8" });
}

export function psql(url: string, sql: string): string {
  const options = ["-qtA", "-v", "ON_ERROR_STOP=1", "-c", sql];
  return execFileSync("psql", [url, ...options], { encoding: "utf8" }).trim();
}

type Json = Record<string, unknown>;

/** Someone who can sign in, and their access to the API. */
export class Person {
  readonly company: Company;
  readonly email: string;
  readonly id: string;
  readonly token: string;

  constructor(company: Company, email: string, id: string, token: string) {
    this.company = company;
    this.email = email;
    this.id = id;
    this.token = token;
  }

  async api<T = { id: string }>(method: string, path: string, data?: unknown): Promise<T> {
    const response = await this.company.request.fetch(`/api${path}`, {
      method,
      headers: { authorization: `Bearer ${this.token}`, "x-tenant": this.company.id },
      ...(data === undefined ? {} : { data }),
    });
    expect(response.ok(), `${method} ${path} : ${await response.text()}`).toBe(true);
    return (response.status() === 204 ? undefined : await response.json()) as T;
  }

  account(name: string, more: Json = {}) {
    return this.api("POST", "/accounts", { name, status: "prospect", ...more });
  }

  /** Adds an industry. The accounts have its key. */
  async industry(name: string, parent: string | null = null) {
    const input = { labels: { fr: name }, parent_id: parent };
    type Row = { id: string; key: string; parent_id: string | null; labels: { fr: string } };
    const all = await this.api<Row[]>("POST", "/accounts/industries", input);
    return all.find((row) => row.labels.fr === name && row.parent_id === parent)!;
  }

  /** Opens a page as this person, already signed in. */
  async open(page: Page, path: string) {
    await page.addInitScript((token) => {
      // Only once: signing out must last.
      if (!sessionStorage.getItem("ready")) localStorage.setItem("crm.session", token);
      sessionStorage.setItem("ready", "yes");
    }, this.token);
    await page.goto(`/${this.company.slug}/${path}`);
  }
}

/** A tenant of its own for each test. */
export class Company {
  readonly id: string;
  readonly slug: string;
  readonly request: APIRequestContext;

  constructor(request: APIRequestContext, name = "Norélia") {
    this.request = request;
    this.slug = `norelia-${randomUUID().slice(0, 8)}`;
    const created = crm("create-tenant", name, "--slug", this.slug);
    this.id = /id\s+(\S+)/.exec(created)![1]!;
  }

  private database(): string {
    return psql(DATABASE_URL, `SELECT database_name FROM system.tenants WHERE id = '${this.id}'`);
  }

  readonly crm = crm;

  /** Runs commands in the system database. */
  system(commands: string) {
    psql(DATABASE_URL, commands);
  }

  /** Runs commands in its database. */
  sql(commands: string) {
    psql(Object.assign(new URL(DATABASE_URL), { pathname: `/${this.database()}` }).href, commands);
  }

  /** Nobody can reach its database any more. */
  close() {
    const name = this.database();
    psql(DATABASE_URL, `ALTER DATABASE "${name}" ALLOW_CONNECTIONS false`);
    psql(
      DATABASE_URL,
      `SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '${name}'`,
    );
  }

  /** Address of the invitation of the first administrator. */
  inviteAdmin(email: string): string {
    return /adresse\s+(\S+)/.exec(crm("invite-admin", this.id, email))![1]!;
  }

  async join(invitation: string, name: string, email: string): Promise<Person> {
    const token = invitation.split("#").at(-1);
    const data = { token, password: PASSWORD, name };
    const response = await this.request.post("/api/auth/invitation", { data });
    expect(response.ok(), await response.text()).toBe(true);
    const session = (await response.json()) as { token: string; user: { id: string } };
    return new Person(this, email, session.user.id, session.token);
  }

  admin(name = "Claire Morvan"): Promise<Person> {
    const email = `${randomUUID()}@norelia.test`;
    return this.join(this.inviteAdmin(email), name, email);
  }

  async member(admin: Person, name: string, permissions: string[]): Promise<Person> {
    const email = `${randomUUID()}@norelia.test`;
    const role = await admin.api("POST", "/roles", { name: `Rôle de ${name}`, permissions });
    const input = { name: `Profil de ${name}`, role_id: role.id };
    const profile = await admin.api("POST", "/profiles", input);
    const invitation = await admin.api<{ token: string }>("POST", "/users/invitations", {
      email,
      profile_id: profile.id,
    });
    return this.join(invitation.token, name, email);
  }
}

/** From the first page of whoever installed the CRM: companies without limit. */
export async function giveOneself(page: Page) {
  await page.getByLabel("Nom du compte client").fill("Groupe Norélia");
  await page.getByRole("button", { name: "Créer le compte client" }).click();
  await page.getByRole("link", { name: "Attribuer des ressources" }).click();
  await page.getByLabel("Sans limite").check();
  await page.getByRole("button", { name: "Attribuer" }).click();
  await expect(page.getByRole("main").getByRole("listitem")).toContainText("sans limite");
  await page.getByRole("link", { name: "Mes entreprises" }).click();
  await expect(page.getByRole("heading", { name: "Créez votre première entreprise" })).toBeVisible();
}

export async function addProperty(admin: Person, property: Json) {
  const schema = await admin.api("PUT", "/schemas/tables/accounts");
  return admin.api("POST", `/schemas/${schema.id}/fields`, property);
}

/** In the grid of a new field or of a new value. */
export async function nameIt(page: Page, name: string, english = name) {
  await page.getByLabel("Nom", { exact: true }).fill(name);
  await page.getByLabel("Nom en anglais", { exact: true }).fill(english);
}

/** The same for the new list of a new field. */
export async function nameList(page: Page, name: string, english = name) {
  await page.getByLabel("Nom de la liste", { exact: true }).fill(name);
  await page.getByLabel("Nom de la liste en anglais", { exact: true }).fill(english);
}

export const test = base.extend<{ company: Company; crash: string | null }>({
  // What the only failure of the page tells, for the tests that make it fail.
  crash: [null, { option: true }],
  company: async ({ request }, provide) => provide(new Company(request)),
  // No page may fail on its own, whatever the test looks at.
  page: async ({ page, crash }, provide) => {
    const failures: string[] = [];
    page.on("pageerror", (error) => failures.push(error.message));
    page.on("console", (message) => {
      if (message.type() === "error" && !message.text().startsWith("Failed to load resource")) {
        failures.push(message.text());
      }
    });
    await provide(page);
    if (crash) expect(failures).not.toEqual([]);
    expect(failures.filter((failure) => !crash || !failure.includes(crash))).toEqual([]);
  },
});
export { expect };

/** With « ⋯ », at the top of the grid. */
export async function act(page: Page, name: string) {
  await page.locator(".pg-header").getByRole("button", { name: "Actions" }).click();
  await page.getByRole("menuitem", { name, exact: true }).click();
}

/** With the « + » of a section: what it offers. */
export async function adding(page: Page, section = "Section sans nom") {
  const name = `Ajouter dans « ${section} »`;
  await page.locator(".arrange").getByRole("button", { name }).first().click();
  return page.getByRole("menu");
}

/** With the « + » of a section: one of the things that it offers. */
export async function addIn(page: Page, name: string | RegExp, section?: string) {
  const menu = await adding(page, section);
  await menu.getByRole("menuitem", { name, ...(typeof name === "string" && { exact: true }) }).click();
}
