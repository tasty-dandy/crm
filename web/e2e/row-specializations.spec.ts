import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3207";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

test.use({ actionTimeout: 15_000 });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("row_specializations", ADDRESS, {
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


const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);

async function shot(page: Page, name: string) {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test("some addresses, links and e-mails have a part of their own", async ({ browser }) => {
  test.slow();
  const { claire, copy, token } = await norelia();
  const inCopy = <T = { id: string }>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const fieldOf = async (table: string, key: string, name: string, required = false) => {
    const { id } = await inCopy("PUT", `/schemas/tables/${table}`);
    const input = { key, labels: { fr: name }, type: "text", required, multiple: false };
    await inCopy("POST", `/schemas/${id}/fields`, input);
  };
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", {
    key: "sales",
    labels: { fr: "Ventes" },
    descriptions: {},
    needs: ["base"],
  });
  const france = {
    matching: "all",
    conditions: [{ type: "field", field: "country", is: "is", value: "FR" }],
  };
  await inCopy("POST", "/guards", {
    key: "france",
    labels: { fr: "Pays est France" },
    object: "accounts.addresses",
    definition: france,
  });
  await inCopy("POST", "/environments/batch/close", { name: "Ventes" });
  const durand = await inCopy("POST", "/accounts", { name: "Durand", status: "customer" });
  const place = { kind: "billing", line1: "1 rue Haute", city: "Lyon", country: "FR", specializations: {} };
  await inCopy("POST", `/accounts/${durand.id}/addresses`, place);
  await inCopy("POST", "/environments/batch");

  // From the linked table in the diagram.
  const page = await pageOf(browser, token);
  await page.setViewportSize({ width: 1500, height: 950 });
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/account`);
  await shows(page, "Comptes");
  const diagram = page.getByRole("region", { name: /^Diagramme/ });
  const add = page.getByRole("menuitem", { name: "Ajouter une spécialisation", exact: true });
  await diagram.getByRole("button", { name: "Adresses, Table liée", exact: true }).click({ button: "right" });
  await add.click();
  await shows(page, "Nouvelle spécialisation");
  await nameIt(page, "Établissement", "Establishment");
  await expect(gridOf(page).getByText("Toutes les lignes", { exact: true })).toBeAttached();
  await gridOf(page).getByRole("combobox", { name: "Guard", exact: true }).selectOption({ label: "Pays est France" });
  await expect(gridOf(page).getByText("Pays est France. 1 adresse sur 1.")).toBeVisible();
  await shot(page, "ligne-nouvelle");
  // The guard is about a row: it cannot be tried there.
  await button(page, "Voir le guard").click();
  await expect(gridOf(page).getByText(/^Cette condition porte sur une ligne/)).toBeVisible(SLOW);
  await page.locator("a.back", { hasText: "Établissement" }).click();
  await shows(page, "Nouvelle spécialisation");
  await button(page, "Créer la spécialisation").click();
  await shows(page, "Établissement");
  await expect(gridOf(page).getByText("Spécialisation de « Adresse »")).toBeVisible();
  const link = diagram.getByRole("button", { name: "Établissement → Adresses, si « Pays est France »", exact: true });
  await expect(link).toBeVisible();
  await expect(page.locator(".objects-side").getByRole("link", { name: "Établissement", exact: true })).toHaveAttribute("aria-current", "true");
  await shot(page, "ligne-reglage");
  await fieldOf("m_sales.base__accounts__establishment", "siret", "SIRET", true);

  // The same from a link, which has no box of its own.
  await page.goto(`${recette}/objets/contact/liaisons/contacts.links`);
  await expect(gridOf(page).getByRole("heading", { name: /^Contacts → / })).toBeVisible(SLOW);
  await diagram.getByRole("button", { name: /^Contacts → Comptes/ }).first().press("Enter");
  await gridOf(page).getByRole("button", { name: "Actions", exact: true }).click();
  await add.click();
  await shows(page, "Nouvelle spécialisation");
  await nameIt(page, "Acheteur", "Buyer");
  await button(page, "Créer la spécialisation").click();
  await shows(page, "Acheteur");
  await expect(diagram.getByRole("button", { name: /^Acheteur → / })).toBeVisible();
  await shot(page, "ligne-lien");
  await fieldOf("m_sales.base__contacts__buyer", "budget", "Budget");
  const mail = { object: "contacts", host: "contacts.emails", key: "consent", labels: { fr: "Consentement" }, kind: "specialization", guard: null };
  await inCopy("POST", "/schemas/modules/sales/linked_tables", mail);
  await fieldOf("m_sales.base__contacts__consent", "proof", "Preuve", true);
  await inCopy("POST", "/environments/batch/close", { name: "Lignes" });

  // In the form of an address: as soon as the country is chosen.
  await page.goto(`${recette}/comptes/${durand.id}`);
  const dialog = page.getByRole("dialog");
  await page.getByRole("button", { name: "Ajouter une adresse" }).click(SLOW);
  const siret = dialog.getByLabel("SIRET");
  await expect(siret).toBeVisible();
  await dialog.getByLabel("Pays").selectOption("Suisse");
  await expect(siret).toHaveCount(0);
  await dialog.getByLabel("Pays").selectOption("France");
  await dialog.getByLabel("Adresse", { exact: true }).fill("3 quai des Brasseurs");
  await dialog.getByLabel("Ville").fill("Nantes");
  await siret.fill("222");
  await shot(page, "ligne-saisie");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("222", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: /^1 rue Haute/ }).click();
  await siret.fill("111");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("111", { exact: true })).toBeVisible();
  await expect(page.getByText("222", { exact: true })).toBeVisible();
  await expect(page.getByText("Établissement, SIRET : vide → 111")).toBeVisible();

  // It no longer applies: what is there is kept, and only read.
  await page.getByRole("button", { name: /^1 rue Haute/ }).click();
  await dialog.getByLabel("Pays").selectOption("Suisse");
  await expect(dialog.getByText("Ne s'applique plus")).toBeVisible();
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("Établissement · Ne s'applique plus")).toBeVisible();
  await shot(page, "ligne-inactive");

  // A contact, its e-mail and its link are made together, with what each of them has.
  await page.goto(`${recette}/contacts/nouveau?compte=${durand.id}`);
  await page.getByLabel("Nom", { exact: true }).fill("Petit");
  await page.getByLabel("E-mail", { exact: true }).fill("petit@durand.test");
  await page.getByLabel("Preuve").fill("Salon 2026");
  await shot(page, "ligne-contact");
  await page.getByRole("button", { name: "Créer le contact", exact: true }).click();
  await page.getByRole("button", { name: "Modifier le lien" }).click(SLOW);
  await dialog.getByLabel("Budget").fill("10 000");
  await dialog.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("10 000", { exact: true })).toBeVisible();
  await page.getByRole("link", { name: "Petit", exact: true }).click();
  await expect(page.getByText("Salon 2026", { exact: true })).toBeVisible(SLOW);
  await expect(page.getByText("10 000", { exact: true })).toBeVisible();
  await shot(page, "ligne-fiche-contact");
});
