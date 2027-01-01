import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3203";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

test.use({ actionTimeout: 15_000 });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("relations", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

async function shot(page: Page, name: string) {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test("two records are related, with a type made in the production", async ({ browser }) => {
  test.slow();
  const { claire, copy, production, token } = await norelia();
  const inCopy = <T = { id: string }>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const live = <T = { id: string }>(method: string, path: string, body?: unknown) =>
    claire<T>(production.id, method, path, body);

  // A module with what goes in the middle, put in production.
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", {
    key: "sales",
    labels: { fr: "Ventes" },
    descriptions: {},
    needs: ["base"],
  });
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "share",
    labels: { fr: "Apport" },
    plurals: { fr: "Apports" },
  });
  const { id: schema } = await inCopy("PUT", "/schemas/tables/m_sales.share");
  await inCopy("POST", `/schemas/${schema}/fields`, {
    key: "rate",
    labels: { fr: "Taux" },
    type: "number",
    required: false,
    multiple: false,
  });
  await inCopy("POST", "/guards", {
    key: "customer",
    labels: { fr: "Client" },
    object: "account",
    definition: {
      matching: "all",
      conditions: [{ type: "field", field: "status", is: "is", value: "customer" }],
    },
  });
  const { number } = await inCopy<{ number: number }>("POST", "/environments/batch/close", {
    name: "Apports",
  });
  await live("POST", `/environments/${copy.id}/update`, { version: number, choices: {} });
  await expect
    .poll(async () => {
      type Shown = { update: { ended_at: string | null; failure: unknown } | null };
      const { update } = await live<Shown>("GET", "/environments");
      expect(update?.failure ?? null).toBeNull();
      return update?.ended_at ?? null;
    }, SLOW)
    .not.toBeNull();
  const account = (name: string, status: string) => live("POST", "/accounts", { name, status });
  const durand = await account("Durand SA", "customer");
  await account("Martin Conseil", "customer");
  await account("Petit Frères", "prospect");

  // In « Modules »: the types change in the production.
  const page = await pageOf(browser, token);
  await page.setViewportSize({ width: 1500, height: 950 });
  const home = `${HOME}/${production.slug}`;
  await page.goto(`${home}/objets/liaisons?module=sales`);
  await expect(page.getByRole("heading", { name: "Types de liaison du module « Ventes »" })).toBeVisible(SLOW);
  await expect(page.getByText("Les types de liaison se modifient ici.")).toBeVisible();
  await page.getByRole("button", { name: "Ajouter un type", exact: true }).click();
  const making = page.getByRole("dialog", { name: "Nouveau type de liaison" });
  const pick = (name: string, option: string) =>
    making.getByRole("combobox", { name, exact: true }).selectOption({ label: option });
  await pick("Relie", "Compte");
  await pick("À", "Compte");
  await nameIt(page, "Apporté par", "Brought by");
  await making.getByRole("textbox", { name: "Dans l'autre sens", exact: true }).fill("A apporté");
  await pick("Combien", "Une seule");
  await expect(making.getByText("Une fiche « Compte » est reliée à une seule fiche « Compte ».")).toBeVisible();
  await pick("Objet au milieu", "Apport");
  await pick("Fiches proposées", "Client");
  await shot(page, "liaison-type");
  await making.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(making).toHaveCount(0);
  const line = page.getByRole("row", { name: /Apporté par/ });
  await expect(line).toContainText("A apporté");
  await expect(line).toContainText("Compte ↔ Compte");
  await expect(line).toContainText("jamais");
  await shot(page, "liaison-types");

  // On a record: only customers are found, and what is in the middle is filled at once.
  await page.goto(`${home}/comptes/${durand.id}`);
  const card = page.locator("section.card", {
    has: page.getByRole("heading", { name: "Liaisons", exact: true }),
  });
  await card.getByRole("button", { name: "Relier à une fiche", exact: true }).click(SLOW);
  const relating = page.getByRole("dialog", { name: "Relier à une fiche" });
  const which = relating.getByRole("combobox", { name: "Quelle liaison" });
  await which.selectOption({ label: "Apporté par" });
  await expect(relating.getByText("Seules les fiches qui remplissent « Client » sont proposées.")).toBeVisible();
  await expect(relating.getByText("Petit Frères")).toHaveCount(0);
  await relating.getByText("Martin Conseil", { exact: true }).click();
  await relating.getByLabel("Taux").fill("5");
  await shot(page, "liaison-relier");
  await relating.getByRole("button", { name: "Relier", exact: true }).click();
  await expect(relating).toHaveCount(0);
  await expect(card.getByRole("row", { name: /Martin Conseil/ })).toContainText("5");
  await expect(page.getByText("a ajouté une liaison « Apporté par »")).toBeVisible();
  await shot(page, "liaison-fiche");

  // What is in the middle opens with a click.
  await card.getByRole("button", { name: /^Apport/ }).click();
  const middle = page.getByRole("dialog", { name: "Apporté par : Martin Conseil" });
  await middle.getByLabel("Taux").fill("7");
  await middle.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(middle).toHaveCount(0);
  await expect(card.getByRole("row", { name: /Martin Conseil/ })).toContainText("7");

  // Another type is made on the way, and is the one chosen then.
  await card.getByRole("button", { name: "Relier à une fiche", exact: true }).click();
  await which.selectOption({ label: "Nouveau type de liaison…" });
  await pick("Module", "Ventes");
  await pick("À", "Compte");
  await nameIt(page, "Partenaire de", "Partner of");
  await making.getByRole("textbox", { name: "Dans l'autre sens", exact: true }).fill("Partenaire de");
  await shot(page, "liaison-type-en-chemin");
  await making.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(making).toHaveCount(0);
  await expect(which.locator("option:checked")).toHaveText("Partenaire de");
  await relating.getByRole("button", { name: "Annuler", exact: true }).click();

  // The other record tells it its own way, and both keep it in their history.
  await card.getByRole("link", { name: "Martin Conseil" }).click();
  await expect(page.getByRole("heading", { name: "Martin Conseil", exact: true })).toBeVisible();
  const other = card.getByRole("row", { name: /Durand SA/ });
  await expect(other).toContainText("A apporté");
  await other.getByRole("button", { name: "Retirer Durand SA" }).click();
  const removing = page.getByRole("dialog", { name: "Retirer la liaison ?" });
  await expect(removing).toContainText("La fiche « Apport » qui va avec sera archivée.");
  await shot(page, "liaison-retirer");
  await removing.getByRole("button", { name: "Retirer", exact: true }).click();
  await expect(card.getByText("Aucune liaison.")).toBeVisible();
  await expect(page.getByText("a retiré la liaison « A apporté »")).toBeVisible();

  // It was used: it is archived, and its objects no longer change.
  await page.goto(`${home}/objets/liaisons?module=sales`);
  await page.getByRole("button", { name: "Apporté par", exact: true }).click(SLOW);
  const type = page.getByRole("dialog", { name: "Apporté par" });
  await expect(type.getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  await shot(page, "liaison-type-utilise");
  await type.getByRole("button", { name: "Archiver" }).click();
  await expect(type).toHaveCount(0);
  await expect(page.getByRole("row", { name: /Apporté par/ })).toContainText("Archivé");
});
