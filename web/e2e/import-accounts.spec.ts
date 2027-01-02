/** Accounts and contacts from a file, with their address, their e-mails and their phones. */
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3219";
const HOME = `http://${ADDRESS}`;
const expect = base.configure({ timeout: 15_000 });

const csv = (name: string, titles: string, rows: string[]) => ({
  name,
  mimeType: "text/csv",
  buffer: Buffer.from(`${[titles, ...rows].join("\n")}\n`),
});
const CUSTOMERS = csv("clients.csv", "Nom;Pays;SIREN;Adresse;Code postal;Ville", [
  "Atelier Nord;France;732 829 320;12 rue des Lilas;69003;Lyon",
  "Maison Orme;France;552 100 554;3 quai Sud;13002;Marseille",
  "Bureau Vela;France;732 829 321;8 rue du Port;44000;Nantes",
]);
const PEOPLE = csv("contacts.csv", "Prénom;Nom;E-mail;Mobile;Société;Fonction", [
  "Ada;Byron;ada@example.com;06 12 34 56 78;Atelier Nord;Directrice",
  "Paul;Petit;paul@example.com;;Maison Orme;Acheteur",
  "Zoé;Martin;zoe@example.com;;Inconnue;",
]);

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const chip = (page: Page, text: string) =>
  page.getByRole("main").getByRole("listitem").filter({ hasText: text });
const target = (page: Page, column: string) => page.getByLabel(new RegExp(`^«\\s${column}\\s» va dans$`));
const goesTo = (page: Page, column: string, field: string) => target(page, column).selectOption({ label: field });
const comesTo = (page: Page, column: string, field: string) => expect(target(page, column)).toHaveValue(field);
const REMINDER = /Une personne anonymisée n'est jamais reconnue/;

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
// Without a language, the browser drops a name with accents.
test.use({ launchOptions: { env: { ...process.env, LC_ALL: "C.UTF-8" } } });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

const noWider = async (page: Page) =>
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);

async function drop(page: Page, file: ReturnType<typeof csv>) {
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: /^Choisir un fichier/ }).click();
  await (await chooser).setFiles(file);
}

test.describe("a file fills the accounts, then the contacts", () => {
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("import_accounts", ADDRESS, {
      CRM_PUBLIC_URL: HOME,
      CRM_SECRET_KEY: "ab".repeat(32),
      CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    });
  });
  test.afterEach(async () => {
    await stop();
    git.stop();
  });
  const { norelia, pageOf } = copiesOn(HOME, () => git);

  test("from the settings to the records, and back", async ({ browser }) => {
    test.setTimeout(240_000);
    const { claire, copy, token } = await norelia();
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    await ask("POST", "/environments/batch");
    for (const [table, key, name, fields] of [
      ["accounts", "siren", "Même SIREN", ["registration_number"]],
      ["contacts", "person", "Même nom et prénom", ["last_name", "first_name"]],
    ] as const) {
      const rule = { key, labels: { fr: name }, fields, loose: true };
      await ask("POST", `/schemas/tables/${table}/duplicate_rules`, rule);
    }
    await ask("POST", "/environments/batch/close", { name: "Doublons" });
    const page = await pageOf(browser, token);
    const home = `${HOME}/${copy.slug}`;

    // The accounts: what the file does not say is chosen once.
    await page.goto(`${home}/imports/nouveau`);
    await page.getByLabel("Remplit").selectOption({ label: "Comptes" });
    await drop(page, CUSTOMERS);
    // Each title finds its field.
    await comesTo(page, "SIREN", "registration_number");
    await comesTo(page, "Adresse", "addresses.line1");
    await comesTo(page, "Code postal", "addresses.postal_code");
    await comesTo(page, "Ville", "addresses.city");
    await expect(page.getByText(REMINDER)).toHaveCount(0);
    const forAll = page.getByRole("region", { name: "Ce que le fichier ne dit pas" });
    await expect(forAll.getByLabel("Responsable")).toHaveValue("");
    // An address has a type.
    await button(page, "Enregistrer et essayer").click();
    await expect(page.getByRole("alert")).toContainText("Adresse · Type");
    await forAll.getByLabel("Adresse · Type").selectOption({ label: "Facturation" });
    await forAll.getByLabel("Responsable").selectOption({ label: "Claire Morvan" });
    await forAll.getByLabel("Remplir un autre champ").selectOption({ label: "Statut" });
    await forAll.getByLabel("Statut").selectOption({ label: "Client" });
    await shot(page, "01-reglage-comptes");
    await page.setViewportSize({ width: 390, height: 844 });
    await noWider(page);
    await shot(page, "02-reglage-comptes-telephone");
    await page.setViewportSize({ width: 1280, height: 900 });
    await button(page, "Enregistrer et essayer").click();

    await expect(chip(page, "1 refusée")).toBeVisible();
    await page.getByRole("button", { name: /^2 à créer/ }).click();
    await button(page, "Ouvrir la ligne 2").click();
    const tried = page.getByRole("region", { name: "Aperçu des fiches" }).locator(".import-tried tbody tr");
    const field = (name: string) =>
      tried.filter({ has: page.getByRole("rowheader", { name: new RegExp(`^${name}( \\(change\\))?$`) }) });
    await expect(field("Adresse · Ville")).toContainText("Lyon");
    await expect(field("Adresse · Type")).toContainText("Facturation");
    await expect(field("Adresse · Pays")).toContainText("France");
    await expect(field("Statut")).toContainText("Client");
    await expect(field("Responsable")).toContainText("Claire");
    await shot(page, "03-apercu-compte");
    await button(page, "Importer").click();
    await expect(chip(page, "2 créées")).toBeVisible();

    // The contacts: their account is looked for, and the screen tells about those anonymised.
    await page.goto(`${home}/imports/nouveau`);
    await page.getByLabel("Remplit").selectOption({ label: "Contacts" });
    await expect(page.getByText(REMINDER)).toBeVisible();
    await drop(page, PEOPLE);
    await comesTo(page, "E-mail", "emails.work");
    await comesTo(page, "Fonction", "accounts.job_title");
    await goesTo(page, "Mobile", "Téléphone · Mobile");
    await comesTo(page, "Société", "accounts.account_id");
    await shot(page, "04-reglage-contacts");
    await button(page, "Enregistrer et essayer").click();
    await expect(chip(page, "1 refusée")).toBeVisible();
    await expect(page.getByText(REMINDER)).toBeVisible();
    await page.getByRole("button", { name: /^2 à créer/ }).click();
    await button(page, "Ouvrir la ligne 2").click();
    await expect(field("E-mail · Professionnel")).toContainText("ada@example.com");
    await expect(field("Compte")).toContainText("Atelier Nord");
    await expect(field("Fonction")).toContainText("Directrice");
    await shot(page, "05-essai-contacts");
    await page.setViewportSize({ width: 390, height: 844 });
    await noWider(page);
    await shot(page, "06-essai-contacts-telephone");
    await page.setViewportSize({ width: 1280, height: 900 });
    await button(page, "Importer").click();
    await expect(chip(page, "2 créées")).toBeVisible();
    const run = page.url();
    await page.goto(`${home}/contacts`);
    await page.getByRole("link", { name: /Byron/ }).first().click();
    await expect(page.getByText("ada@example.com")).toBeVisible();
    await expect(page.getByText("Atelier Nord").first()).toBeVisible();
    await shot(page, "07-fiche-contact");

    await page.goto(run);
    await button(page, "Annuler cet import").click();
    await page.getByRole("dialog").getByRole("button", { name: "Annuler cet import" }).click();
    await expect(chip(page, "2 archivées")).toBeVisible();
    await page.close();
  });
});
