import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { MESSAGING, postal, type Site, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3168";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;

test.beforeAll(async () => {
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("approved_sites", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  site.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);

const gridOf = (page: Page) => page.locator(".pg");

test("nothing calls the site that an agent chose before a person approved it", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  await postal(all);
  site.state.calls = [];

  // An agent that works for Claire writes a contract and a service.
  const profile = await claire<{ id: string }>(copy.id, "POST", "/access-profiles", {
    name: "Modules",
    permissions: ["schemas.write", "schemas.create_modules"],
  });
  const { key } = await claire<{ key: string }>(copy.id, "POST", "/connections", {
    name: "Claude",
    access_profile_id: profile.id,
    end: "never",
  });
  const agent = async <T>(method: string, path: string, body?: unknown) => {
    const response = await fetch(`${HOME}/api/v1/views/modules${path}`, {
      method,
      headers: { "content-type": "application/json", authorization: `Bearer ${key}` },
      ...(body !== undefined && { body: JSON.stringify(body) }),
    });
    const text = await response.text();
    expect(response.ok, `${method} ${path} : ${text}`).toBe(true);
    return JSON.parse(text) as T;
  };
  /** As an agent does: it reads what an action takes, then does it. */
  const act = async (on: string, action: string, values: unknown) => {
    const path = `/records/${on}/actions/${action}`;
    const { request } = await agent<{ request?: string }>("GET", path);
    return agent<{ key: string; note: string | null }>("POST", path, { values, request });
  };
  const { records } = await agent<{ records: { key: string; values: { name: string } }[] }>("GET", "/records");
  const module = records.find(({ values }) => values.name === "Adresses postales")!.key;
  const added = { name: "Adresses", url: `${site.state.url}/postal.yaml` };
  const contract = await act(module, "add_contract", added);
  expect(contract.note).toContain(`une personne doit valider ${site.state.url}`);
  const service = await act(module, "add_service", {
    "labels.fr": "Envoyer un SMS",
    "labels.en": "Send SMS",
    contract: "m_postal:adresses",
    method: "POST /sms",
    effect: "reads",
    inputs: [{ "labels.fr": "Numéro", "labels.en": "Number", required: true }],
    body: '{ "to": $.number, "text": "Bonjour" }',
    keep: '{ "id": $.id }',
  });

  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;

  // Trying the service shows what would leave, and leads to the contract.
  await page.goto(`${recette}/objets/services/${service.key}`);
  const attempt = page.getByRole("region", { name: "Essayer" });
  await attempt.getByLabel("Numéro").fill("0612", SLOW);
  await expect(attempt.getByText('"0612"')).toBeVisible();
  await attempt.getByRole("button", { name: "Essayer" }).click();
  await expect(attempt).toContainText("n'est pas encore validé : rien n'est parti.");
  expect(site.state.calls).toEqual([]);
  await attempt.getByRole("link", { name: "Ouvrir le contrat" }).click();

  // The contract says who added it, and what waits.
  const banner = page.locator(".banner").filter({ hasText: "Ce contrat a été ajouté par un agent." });
  await expect(banner).toContainText(`Aucun service ne peut appeler ${site.state.url}`, SLOW);
  const grid = gridOf(page);
  await expect(grid).toContainText("Claire Morvan, via Claude");
  await expect(grid.getByText("À valider", { exact: true })).toBeVisible();
  const family = await opened(page, "Contrats externes");
  await expect(family.getByTitle("À valider")).toBeVisible();

  // Whoever cannot make modules sees it too, and who can.
  const hugo = await pageOf(browser, await member(all, "Hugo", ["schemas.write"]));
  await hugo.goto(page.url());
  await expect(hugo.locator(".banner.warm").filter({ hasText: "agent" })).toContainText("« Créer des modules »", SLOW);
  await expect(hugo.getByRole("button", { name: "Valider ce site…" })).toHaveCount(0);
  await hugo.close();

  const open = banner.getByRole("button", { name: "Valider ce site…" });
  await open.click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Claude, pour Claire Morvan");
  await expect(dialog).toContainText("Envoyer un SMS");
  await expect(dialog).toContainText("l'accord d'un administrateur");
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await expect(banner).toBeVisible();
  await open.click();
  await dialog.getByRole("button", { name: "Valider ce site" }).click();
  await expect(banner).toBeHidden();
  await expect(grid.getByText("Validé", { exact: true })).toBeVisible();
  await expect(grid).toContainText("Par Claire Morvan");
  await expect(family.getByTitle("À valider")).toHaveCount(0);

  // Another site is to approve again.
  await act(contract.key, "update", {
    file: MESSAGING.replace("url: /v2", `url: "http://localhost:1/v2"`).replace(", { url: /test }", ""),
  });
  await page.reload();
  await expect(page.locator(".banner.warm").filter({ hasText: "autre site" })).toContainText(
    "La version 2.1 appelle un autre site : http://localhost:1.",
    SLOW,
  );
  await act(contract.key, "update", {
    file: MESSAGING.replace("url: /v2", `url: "${site.state.url}/v2"`).replace(", { url: /test }", ""),
  });
  await page.reload();

  // It was approved already. Going back on it stops everything.
  await grid.getByRole("button", { name: "Retirer la validation…" }).click(SLOW);
  await expect(dialog).toContainText("Services qui n'appelleront plus rien : Envoyer un SMS");
  await dialog.getByRole("button", { name: "Retirer la validation" }).click();
  await expect(dialog).toBeHidden();
  await expect(grid.getByText("À valider", { exact: true })).toBeVisible();
  await expect(banner).toBeVisible();
  expect(site.state.calls).toEqual([]);
  expect(failures).toEqual([]);
});
