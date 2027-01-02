/** Rows of a file that look like records: the person says what each one is. */
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3218";
const HOME = `http://${ADDRESS}`;
const expect = base.configure({ timeout: 15_000 });

const FILE = {
  name: "clients.csv",
  mimeType: "text/csv",
  buffer: Buffer.from(
    [
      "Nom;Pays;SIREN",
      "Brasserie des Quais;France;732 829 320",
      "Atelier Nord;France;552 100 554",
      "Ateliers Nord;France;",
      "Maison Ormes;France;",
      "Garage Vela;France;",
      "",
    ].join("\n"),
  ),
};

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const chip = (page: Page, text: string) =>
  page.getByRole("main").getByRole("listitem").filter({ hasText: text });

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

async function onPhone(page: Page, name: string) {
  await page.setViewportSize({ width: 390, height: 844 });
  await noWider(page);
  await shot(page, name);
  await page.setViewportSize({ width: 1280, height: 900 });
}

test.describe("rows look like records", () => {
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("import_alike", ADDRESS, {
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

  test("they are settled before the import, and after it", async ({ browser }) => {
    test.setTimeout(240_000);
    const { claire, copy, token } = await norelia();
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    await ask("POST", "/environments/batch");
    await ask("POST", "/schemas/tables/accounts/duplicate_rules", {
      key: "siren", labels: { fr: "Même SIREN" }, fields: ["registration_number"], loose: true,
    });
    await ask("POST", "/schemas/tables/accounts/duplicate_rules", {
      key: "near", labels: { fr: "Noms proches" }, fields: ["name"], loose: true,
      alike: { name: { level: "normal", ignored: null } },
    });
    await ask("POST", "/environments/batch/close", { name: "Doublons" });
    for (const name of ["Brasserie du Quai", "Maison Orme"]) {
      await ask("POST", "/accounts", { name, status: "customer" });
    }
    const page = await pageOf(browser, token);

    await page.goto(`${HOME}/${copy.slug}/imports/nouveau`);
    await page.getByLabel("Remplit").selectOption({ label: "Comptes" });
    const chooser = page.waitForEvent("filechooser");
    await page.getByRole("button", { name: /^Choisir un fichier/ }).click();
    await (await chooser).setFiles(FILE);
    // The settings say what this rule does, beside the one that is sure.
    await expect(page.getByText(/Même SIREN/)).toBeVisible();
    await expect(page.getByText(/Noms proches.+sans jamais la refuser/)).toBeVisible();
    await shot(page, "01-reglage");
    await button(page, "Enregistrer et essayer").click();

    // Nothing is refused. What is left unsaid is told before the import.
    await expect(chip(page, "3 à trancher")).toBeVisible();
    await expect(chip(page, "2 à créer")).toBeVisible();
    await expect(page.getByText(/Si vous importez sans trancher, elles resteront de côté/)).toBeVisible();
    await page.getByRole("link", { name: "Voir ces lignes" }).click();
    await expect(page.getByRole("heading", { name: /^3 lignes ressemblent/ })).toBeFocused();
    const list = page.getByRole("table", { name: "Lignes qui ressemblent à une fiche" });
    await expect(list.getByRole("row", { name: /Ateliers Nord/ })).toContainText("Ligne 3 du fichier");
    await shot(page, "02-essai");
    await onPhone(page, "03-essai-telephone");

    // With the keyboard only.
    await button(page, "Ouvrir la ligne 2").focus();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("heading", { name: "Brasserie des Quais, ligne 2" })).toBeFocused();
    const near = page.getByRole("table", { name: "Fiches qui ressemblent à cette ligne" });
    await expect(near.getByRole("row", { name: /Brasserie du Quai/ })).toBeVisible();
    await shot(page, "04-ligne");
    await page.setViewportSize({ width: 390, height: 844 });
    const box = await page.getByRole("button", { name: /^Mettre à jour cette fiche/ }).boundingBox();
    expect(box!.x + box!.width).toBeLessThanOrEqual(390);
    await onPhone(page, "05-ligne-telephone");
    await page.getByRole("button", { name: /^Mettre à jour cette fiche.+Brasserie du Quai/ }).focus();
    await page.keyboard.press("Enter");
    await expect(page.getByText(/Ligne 2\s: À mettre à jour\s: «\sBrasserie du Quai\s»\./)).toBeVisible();
    await expect(chip(page, "2 à trancher")).toBeVisible();
    await expect(chip(page, "1 à mettre à jour")).toBeVisible();

    // They can change their mind until the import.
    await page.getByRole("button", { name: /^Tranchées/ }).click();
    await button(page, "Ouvrir la ligne 2").click();
    await button(page, "Ne pas importer").click();
    await expect(chip(page, "1 à ne pas importer")).toBeVisible();
    await button(page, "Ouvrir la ligne 2").click();
    await page.getByRole("button", { name: /^Mettre à jour cette fiche/ }).click();
    await expect(chip(page, "1 à mettre à jour")).toBeVisible();
    await shot(page, "06-tranchees");

    // Imported with two of them unsaid: they wait.
    await button(page, "Importer").click();
    await expect(page.getByRole("heading", { name: "Ce qui a été importé" })).toBeVisible();
    await expect(chip(page, "2 créées")).toBeVisible();
    await expect(chip(page, "1 mise à jour")).toBeVisible();
    await expect(chip(page, "2 à trancher")).toBeVisible();
    await expect(page.getByRole("button", { name: /^À trancher/ })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByText(/^Ligne 2\s: À mettre à jour/)).toHaveCount(0);
    await shot(page, "07-apres-import");
    await button(page, "Toutes les créer quand même").click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("2 lignes sont concernées");
    await shot(page, "08-toutes");
    await dialog.getByRole("button", { name: "Toutes les créer quand même" }).click();
    await expect(chip(page, "4 créées")).toBeVisible();
    await expect(chip(page, "à trancher")).toHaveCount(0);
    await shot(page, "09-fini");
    await onPhone(page, "10-fini-telephone");
    const names = await ask<{ items: { name: string }[] }>("GET", "/accounts?sort=name&limit=50");
    expect(names.items.map(({ name }) => name)).toEqual([
      "Atelier Nord", "Ateliers Nord", "Brasserie des Quais", "Garage Vela", "Maison Orme", "Maison Ormes",
    ]);
    await page.context().close();
  });
});
