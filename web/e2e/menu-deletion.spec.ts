import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { familyOf, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { INSTALLATION, sales } from "./installation.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3223";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("menu_deletion", ADDRESS, {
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

const labels = (fr: string) => ({ fr, en: fr });
const trash = (page: Page, family: string, name: string) =>
  familyOf(page, family).getByRole("button", { name: `Supprimer « ${name} »`, exact: true });
const asked = (page: Page) => page.getByRole("dialog");

test("the menu « Modules » deletes what it lists", async ({ browser }) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const { claire, copy } = all;
  await sales(all);
  const make = (path: string, input: unknown) =>
    claire<{ id: string }>(copy.id, "POST", path, input);
  const { id: workflow } = await make("/workflows/sales", INSTALLATION);
  await make("/workflows/module-automations/sales", {
    key: "welcome",
    labels: labels("Accueil"),
    object: "account",
    definition: {
      starts: [],
      boxes: [
        {
          key: "box_1",
          service: "crm:create_record",
          context: { object: "account" },
          values: { name: { mode: "constant", value: "Nouveau" }, status: { mode: "constant", value: "prospect" } },
        },
      ],
    },
    places: {},
  });
  await make("/schemas/events", { module: "sales", key: "wanted", labels: labels("Installation voulue") });
  await make("/widgets/pages/sales", { key: "follow_up", labels: labels("Suivi"), in_menu: true });
  await make("/schemas/modules/sales/objects", {
    key: "deal",
    labels: labels("Opportunité"),
    plurals: labels("Opportunités"),
  });
  await make("/widgets", {
    labels: labels("Combien d'opportunités"),
    component: "number",
    object: "m_sales:deal",
    definition: { places: { value: [{ type: "calculation", calculation: "count" }] } },
  });
  await make("/schemas/norms", {
    labels: labels("Numéro de contrat"),
    pattern: "CT-[0-9]{4}",
    example: "CT-2026",
    messages: labels("Comme CT-2026."),
  });
  await make("/services/categories", { key: "messages", labels: labels("Messages") });

  const module = `${HOME}/${copy.slug}/objets/nos-modules/sales`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(module);

  // Even while a step is on the screen, which has its own button.
  const workflows = await opened(page, "Workflows");
  await workflows.getByRole("link", { name: "Installation" }).click();
  await expect(page).toHaveURL(`${module.replace("/nos-modules/sales", "")}/workflows/${workflow}`);
  if (process.env["SHOTS"]) {
    await expect(page.locator(".react-flow__node").first()).toBeVisible(SLOW);
    await page.screenshot({ path: `${process.env["SHOTS"]}/menu-corbeille.png` });
  }
  await trash(page, "Workflows", "Installation").click();
  await expect(asked(page)).toContainText("Supprimer « Installation » ?");
  // Nothing goes before someone says so, and it is asked only once.
  await asked(page).getByRole("button", { name: "Annuler" }).click();
  await expect(asked(page)).toHaveCount(0);
  await page.reload();
  await expect(workflows.getByRole("link", { name: "Installation" })).toBeVisible(SLOW);
  await expect(asked(page)).toHaveCount(0);

  // An object of the CRM stays.
  await page.goto(`${HOME}/${copy.slug}/objets/account`);
  const objects = familyOf(page, "Objets");
  await expect(objects.getByRole("link", { name: "Compte" })).toBeVisible(SLOW);
  await expect((await opened(page, "Guards")).getByRole("link", { name: "Client" })).toBeAttached();
  await expect(objects.locator(".family-delete")).toHaveCount(0);

  // The question is in the panel on the right: it opens for it.
  await page.getByRole("button", { name: "Masquer la grille" }).click();

  for (const [family, name] of [
    ["Workflows", "Installation"],
    ["Automatismes", "Accueil"],
    ["Évènements", "Installation voulue"],
    ["Widgets", "Combien d'opportunités"],
    ["Pages", "Suivi"],
    ["Objets", "Opportunité"],
    ["Guards", "Client"],
    ["Normes", "Numéro de contrat"],
    ["Catégories de services", "Messages"],
  ] as const) {
    await test.step(`${family}: ${name}`, async () => {
      await page.goto(module);
      await opened(page, family);
      const link = familyOf(page, family).getByRole("link", {
        // What uses it can follow.
        name: new RegExp(`^${name}`),
      });
      await link.hover(SLOW);
      await trash(page, family, name).click();
      await expect(asked(page)).toContainText(`Supprimer « ${name} » ?`, SLOW);
      await asked(page).getByRole("button", { name: /^Supprimer/ }).click();
      await expect(asked(page)).toHaveCount(0, SLOW);
      await page.goto(module);
      await expect(familyOf(page, family)).toBeVisible(SLOW);
      await expect(link).toHaveCount(0);
    });
  }
  expect(failures).toEqual([]);

  // Whoever only reads has none.
  const lea = await member(all, "Léa", ["accounts.read"]);
  const hers = await pageOf(browser, lea);
  await hers.goto(`${HOME}/${copy.slug}/objets/account`);
  await expect(hers.getByRole("navigation", { name: "Objets", exact: true })).toBeVisible(SLOW);
  await expect(hers.locator(".family-delete")).toHaveCount(0);
});
