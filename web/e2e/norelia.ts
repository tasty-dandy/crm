/** A company with a copy, where its modules are made. */
import { type Browser, expect as base, type Page } from "@playwright/test";
import { PASSWORD } from "./company.ts";
import type { startGit } from "./git.ts";

// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

export function copiesOn(home: string, git: () => Awaited<ReturnType<typeof startGit>>) {
  async function call<T>(token: string, tenant: string, method: string, path: string, body?: unknown) {
    const response = await fetch(`${home}/api${path}`, {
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
    const repository = { url: git().state.address, username: null, key: git().state.writer };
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

  return { norelia, member, pageOf };
}
