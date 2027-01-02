/** How long the records of an object are kept: set in the modules of a copy, followed in production. */
import type { Page } from "@playwright/test";
import { expect, psql, test } from "./company.ts";
import { DATABASE_URL } from "./environment.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { putInProduction } from "./production.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3224";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ actionTimeout: 15_000 });

let stop: () => Promise<void>;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("object_retention", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(async () => {
  await stop();
  git.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);

async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/object-${name}.png`, fullPage: true });
}

/** Runs commands in the database of a company, or of a copy. */
function sql(tenant: string, commands: string) {
  const at = (name: string) => Object.assign(new URL(DATABASE_URL), { pathname: `/${name}` }).href;
  const named = `SELECT database_name FROM system.tenants WHERE id = '${tenant}'`;
  psql(at(psql(at("crm_e2e_object_retention"), named)), commands);
}

/** As if nothing had happened about them for this long. */
const older = (time: string, name: string) => `
  ALTER TABLE m_sales.lead DISABLE TRIGGER USER;
  UPDATE m_sales.lead SET created_at = now() - interval '${time}' WHERE name = '${name}';
  ALTER TABLE m_sales.lead ENABLE TRIGGER USER;
  ALTER TABLE kernel.events DISABLE TRIGGER USER;
  UPDATE kernel.events SET occurred_at = now() - interval '${time}'
    WHERE entity_id IN (SELECT id FROM m_sales.lead WHERE name = '${name}');
  ALTER TABLE kernel.events ENABLE TRIGGER USER;`;

test("the records of an object are kept as long as its settings say", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy, production, token } = all;
  type Ask = <T = { id: string }>(method: string, path: string, body?: unknown) => Promise<T>;
  const here: Ask = (method, path, body) => claire(copy.id, method, path, body);
  const live: Ask = (method, path, body) => claire(production.id, method, path, body);
  const close = () => here("POST", "/environments/batch/close", { name: "Conservation" });

  await here("POST", "/environments/batch");
  const sales = { key: "sales", labels: { fr: "Ventes" }, descriptions: {}, needs: [] };
  await here("POST", "/schemas/modules", sales);
  for (const [key, one, several] of [
    ["lead", "Lead", "Leads"],
    ["contract", "Contrat", "Contrats"],
  ] as const) {
    const names = { labels: { fr: one }, plurals: { fr: several } };
    await here("POST", "/schemas/modules/sales/objects", { key, ...names });
    const { id } = await here("PUT", `/schemas/tables/m_sales.${key}`);
    const mail = { key: "email", labels: { fr: "E-mail" }, type: "text", personal: true };
    await here("POST", `/schemas/${id}/fields`, mail);
    const ends = { key: "ends_on", labels: { fr: "Date de fin" }, type: "date" };
    await here("POST", `/schemas/${id}/fields`, ends);
  }
  const records = async (ask: Ask, tenant: string) => {
    for (const [name, time] of [
      ["Julie Lambert", "3 years"],
      ["Karim Benali", "3 years"],
      ["Anne Morel", "2 years"],
    ] as const) {
      const extended = { email: "someone@example.com" };
      await ask("POST", "/records/sales/lead", { name, assigned_user_id: null, extended });
      sql(tenant, older(time, name));
    }
    for (const [name, extended] of [
      ["C-1", {}],
      ["C-2", { ends_on: "2015-01-31" }],
    ] as const) {
      await ask("POST", "/records/sales/contract", { name, assigned_user_id: null, extended });
    }
  };
  await records(here, copy.id);

  // Nothing is chosen: it is told, and prevents nothing.
  const page = await pageOf(browser, token);
  const main = page.getByRole("main");
  const years = page.getByLabel("Garder les fiches");
  const from = page.getByLabel("À compter de");
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  await page.goto(`${HOME}/${copy.slug}/objets/m_sales:lead`);
  await expect(years).toHaveValue("none", SLOW);
  await expect(from).toHaveCount(0);
  await expect(main).toContainText("Cet objet a 1 champ « RGPD » et aucune durée.");
  await years.scrollIntoViewIfNeeded();
  await shot(page, "1-none");
  // How many leave with it is told before it is saved.
  await years.selectOption("2 ans");
  await expect(from).toHaveValue("last_activity");
  await expect(main).toContainText(/3 fiches de plus seront anonymisées à partir du /);
  await expect(main).not.toContainText("aucune durée");
  await years.scrollIntoViewIfNeeded();
  await shot(page, "2-shorter");
  await years.selectOption("3 ans");
  await expect(main).toContainText(/2 fiches de plus seront anonymisées à partir du /);
  await save.click();
  await expect(main).not.toContainText("fiches de plus");
  await page.reload();
  await expect(years).toHaveValue("3", SLOW);

  await page.goto(`${HOME}/${copy.slug}/objets/m_sales:contract`);
  await years.selectOption("10 ans");
  await from.selectOption("Date de fin");
  await expect(main).toContainText(
    "1 fiche n'a pas de « Date de fin » : elle est gardée tant qu'elle est vide.",
  );
  await years.scrollIntoViewIfNeeded();
  await shot(page, "3-date");
  await save.click();
  await expect(main).not.toContainText("fiche de plus");

  // Without the right, the setting is read with the reason.
  const hugo = await member(all, "Hugo", ["m_sales:lead.read"]);
  const other = await pageOf(browser, hugo);
  await other.goto(`${HOME}/${copy.slug}/objets/m_sales:lead`);
  await expect(other.getByRole("main")).toContainText("Garder les fiches", SLOW);
  await expect(other.getByLabel("Garder les fiches", { exact: true })).toHaveCount(0);
  await expect(other.getByRole("main")).toContainText("Lecture seule");
  await shot(other, "4-locked");
  await other.close();
  await close();
  const update = `${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`;
  await page.goto(update);
  await putInProduction(page);

  // All the types of records are followed at the same place.
  await records(live, production.id);
  await page.goto(`${HOME}/${production.slug}/reglages/donnees-personnelles`);
  const types = page.getByRole("table", { name: "Combien de temps les fiches sont gardées" });
  await expect(types.getByRole("row", { name: /^Contacts/ })).toContainText("Dernière activité", SLOW);
  await expect(types.getByRole("row", { name: /^Contrats/ })).toContainText("Date de fin");
  await expect(page.getByLabel("Anonymiser un contact après")).toBeVisible();
  await page.getByRole("link", { name: "Leads : 2 fiches bientôt concernées" }).click();
  await expect(main).toContainText("2 fiches bientôt anonymisées.");
  await expect(main).toContainText(/Dernière activité le .+\. Anonymisée le .+\./);
  await shot(page, "5-followed");
  await page.setViewportSize({ width: 375, height: 800 });
  await shot(page, "6-phone");
  const over = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(over).toBe(0);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole("button", { name: "Garder 3 ans de plus : Julie Lambert" }).click();
  await expect(main).toContainText("1 fiche bientôt anonymisée.");
  await page.getByRole("link", { name: "Karim Benali" }).click();
  await expect(page.getByRole("heading", { name: "Karim Benali" })).toBeVisible();
  await page.goBack();
  await page.getByRole("button", { name: "Tout garder" }).click();
  await expect(main).toContainText("Aucune fiche. Une fiche apparaît ici 30 jours avant.");
  await page.getByRole("link", { name: "Régler dans Modules : Contrats" }).click();
  await expect(main).toContainText("À compter de", SLOW);

  // Shorter: the page that puts it in production tells how many leave there.
  await here("POST", "/environments/batch");
  await page.goto(`${HOME}/${copy.slug}/objets/m_sales:lead`);
  await years.selectOption("2 ans");
  await expect(main).toContainText(/1 fiche de plus sera anonymisée à partir du /);
  await save.click();
  await expect(main).not.toContainText("fiche de plus");
  await close();
  await page.goto(update);
  const sooner = page.getByRole("region", { name: "Fiches gardées moins longtemps" });
  await expect(sooner).toContainText(/Leads\s: 1 fiche de plus sera anonymisée à partir du /, SLOW);
  await shot(page, "7-production");

  // Once it is done, the record says so and nothing of it can be changed.
  sql(
    production.id,
    `ALTER TABLE m_sales.lead DISABLE TRIGGER USER;
     UPDATE m_sales.lead SET archived_at = now(), anonymised_at = now() WHERE name = 'Anne Morel';
     ALTER TABLE m_sales.lead ENABLE TRIGGER USER;`,
  );
  type Found = { items: { id: string }[] };
  const { items } = await live<Found>("GET", "/records/sales/lead?archived=true");
  await page.goto(`${HOME}/${production.slug}/fiches/sales/lead/${items[0]!.id}`);
  await expect(main).toContainText("Cette fiche ne se modifie plus.", SLOW);
  await expect(page.getByRole("button", { name: "Restaurer" })).toHaveCount(0);
  await shot(page, "8-record");
});
