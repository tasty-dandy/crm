import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3137";
const HOME = `http://${ADDRESS}`;
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("view_readers", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);

test("whoever changes a view that connections read is told before", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, production, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const sales = { labels: { fr: "Ventes" }, descriptions: {} };
  await inCopy("POST", "/schemas/modules", { key: "sales", needs: [], ...sales });
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "deal",
    labels: { fr: "Opportunité" },
    plurals: { fr: "Opportunités" },
  });
  const content = [
    { type: "list", key: "list", object: "m_sales:deal", columns: ["record.assigned_user_id", "record.created_at"] },
  ];
  const sections = [{ key: "main", width: "full", arrangement: "top", content }];
  const pages = "/widgets/pages/sales";
  await inCopy("POST", pages, { key: "follow_up", labels: { fr: "Suivi" } });
  const screen = "m_sales:page:follow_up";
  const [made] = await inCopy<{ version: string; roles: string[] }[]>("GET", "/widgets/pages");
  const layout = await inCopy<{ version: string }>("GET", `/widgets/screens/${screen}/layout`);
  await inCopy("PUT", `${pages}/follow_up`, {
    version: made!.version,
    labels: { fr: "Suivi" },
    in_menu: true,
    follows: null,
    roles: made!.roles,
    layout: { version: layout.version, sections },
  });

  /** A program reads the view there. */
  const reads = async (tenant: string, name: string) => {
    const permissions = ["m_sales:deal.read", `${screen}.read`];
    const profile = await claire<{ id: string }>(tenant, "POST", "/access-profiles", {
      name,
      permissions,
    });
    const asked = { name, access_profile_id: profile.id, end: "never" };
    const { key } = await claire<{ key: string }>(tenant, "POST", "/connections", asked);
    const view = `${HOME}/api/v1/views/sales.follow_up.list/records`;
    const answer = await fetch(view, { headers: { authorization: `Bearer ${key}` } });
    expect(answer.status).toBe(200);
  };
  await reads(copy.id, "Site web");
  const hugo = await member(all, "Hugo", ["schemas.create_modules", "m_sales:deal.read"]);

  const edited = `${HOME}/${copy.slug}/objets/nos-modules/sales/pages/follow_up`;
  const dialog = (page: Page) => page.getByRole("dialog");
  const save = (page: Page) =>
    page.getByRole("button", { name: "Enregistrer", exact: true }).click(SLOW);
  const takeOut = async (page: Page) => {
    await page.goto(edited);
    await page.getByRole("button", { name: "Régler « La liste « Opportunités » »" }).click(SLOW);
    await page.getByRole("button", { name: "Retirer Créée le", exact: true }).click();
    await save(page);
    await expect(dialog(page)).toContainText("Retirer la colonne « Créée le » ?", SLOW);
    await expect(dialog(page)).toContainText(
      "1 connexion de cet environnement a lu la vue « Suivi » ces 30 derniers jours. Elle ne recevra plus cette colonne.",
    );
  };

  // Someone who does not manage the connections only knows how many there are.
  const his = await pageOf(browser, hugo);
  await takeOut(his);
  await expect(dialog(his)).toContainText("Seul leur nombre est montré");
  await expect(dialog(his)).not.toContainText("Site web");
  await his.close();

  const page = await pageOf(browser, all.token);
  await takeOut(page);
  const line = dialog(page).getByRole("row").filter({ hasText: "Site web" });
  await expect(line).toContainText("Clé d'API");
  await expect(line).toContainText("Claire Morvan");
  await expect(line).toContainText("aujourd’hui");
  await dialog(page).getByRole("button", { name: "Annuler" }).click();
  await expect(dialog(page)).toHaveCount(0);
  // What was done on the page is still there, to save or not.
  await expect(page.getByText("Modifications enregistrées.")).toHaveCount(0);
  await save(page);
  await dialog(page).getByRole("button", { name: "Enregistrer quand même" }).click(SLOW);
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  // In production, before the version is put there.
  const update = async (name: string) => {
    await inCopy("POST", "/environments/batch/close", { name });
    await page.goto(`${HOME}/${production.slug}/reglages/environnements`);
    await page.getByRole("link", { name: /Recette/ }).first().click(SLOW);
    await page.getByRole("link", { name: /^Passer Production/ }).click(SLOW);
    await expect(page.getByRole("heading", { name: `Mettre « ${name} » en production` })).toBeVisible(SLOW);
  };
  const warning = page.getByText("Des connexions lisent des vues qui changent.");
  await update("Suivi");
  await expect(page.getByRole("button", { name: "Mettre en production" })).toBeVisible(SLOW);
  await expect(warning).toHaveCount(0);
  await page.getByRole("button", { name: "Mettre en production" }).click();
  await expect(page.getByText("est en production.")).toBeVisible({ timeout: 60_000 });
  await reads(production.id, "Export");
  await inCopy("POST", "/environments/batch");
  await page.goto(edited);
  await page.getByLabel("Y figurer", { exact: true }).selectOption("Non", SLOW);
  await save(page);
  await expect(dialog(page)).toContainText("Elle n'y aura plus accès.", SLOW);
  await dialog(page).getByRole("button", { name: "Enregistrer quand même" }).click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await update("Moins");
  await expect(warning).toBeVisible(SLOW);
  const view = page.getByRole("row").filter({ hasText: "Suivi" });
  await expect(view).toContainText("La page quitte le menu");
  await expect(view).toContainText("1 connexion : Export");
  await page.getByRole("button", { name: "Appliquer quand même" }).click();
  await expect(page.getByText("est en production.")).toBeVisible({ timeout: 60_000 });
});
