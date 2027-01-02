/** An import whose new records are completed by a preset. */
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3221";
const HOME = `http://${ADDRESS}`;
const expect = base.configure({ timeout: 15_000 });

const csv = (name: string, titles: string, rows: string[]) => ({
  name,
  mimeType: "text/csv",
  buffer: Buffer.from(`${[titles, ...rows].join("\n")}\n`),
});
const VISITORS = csv("visiteurs.csv", "Nom;SIREN;Téléphone", ["Atelier Nord;732 829 320;", "Maison Orme;552 100 554;"]);
const WITH_ORIGIN = csv("origines.csv", "Nom;Origine", ["Bureau Vela;Site internet", "Maison Lumen;"]);

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const chip = (page: Page, text: string) =>
  page.getByRole("main").getByRole("listitem").filter({ hasText: text });
const forAll = (page: Page) => page.getByRole("region", { name: "Ce que le fichier ne dit pas" });
const choice = (page: Page) => forAll(page).getByLabel("Preset", { exact: true });
const given = (page: Page) => forAll(page).getByRole("list", { name: "Ce que ce preset remplit" });
const line = (page: Page, name: string) => given(page).getByRole("listitem").filter({ hasText: name });
const tried = (page: Page, name: string) =>
  page
    .getByRole("region", { name: "Aperçu des fiches" })
    .locator(".import-tried tbody tr")
    .filter({ has: page.getByRole("rowheader", { name, exact: true }) });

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

test.describe("a preset completes the records that a file makes", () => {
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("import_presets", ADDRESS, {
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

  test("from its choice to its end", async ({ browser }) => {
    test.setTimeout(240_000);
    const { claire, copy, token } = await norelia();
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    const page = await pageOf(browser, token);
    const home = `${HOME}/${copy.slug}`;
    const open = async (file: ReturnType<typeof csv>) => {
      await page.goto(`${home}/imports/nouveau`);
      await page.getByLabel("Remplit").selectOption({ label: "Comptes" });
      await drop(page, file);
      await expect(forAll(page)).toBeVisible();
    };
    // Without any preset, there is nothing to choose.
    await open(VISITORS);
    await expect(choice(page)).toHaveCount(0);

    await ask("POST", "/environments/batch");
    const { id: schema } = await ask<{ id: string }>("PUT", "/schemas/tables/accounts");
    await ask("POST", `/schemas/${schema}/fields`, {
      key: "origin",
      labels: { fr: "Origine" },
      type: "list",
      multiple: false,
      new_list: { labels: { fr: "Origines" }, tree: false },
    });
    await ask("POST", `/schemas/${schema}/fields`, {
      key: "seller",
      labels: { fr: "Commercial" },
      type: "link",
      multiple: false,
      target: "user",
    });
    const lists = await ask<{ key: string; labels: { fr: string } }[]>("GET", "/schemas/lists");
    const { key: list } = lists.find(({ labels }) => labels.fr === "Origines")!;
    for (const [key, name] of [["fair", "Salon"], ["website", "Site internet"]]) {
      await ask("POST", `/schemas/lists/${list}/values`, { key, labels: { fr: name }, parent_id: null });
    }
    const constant = (value: string) => ({ mode: "constant", value });
    const fair = await ask<{ id: string }>("POST", "/presets", {
      target: "accounts",
      labels: { fr: "Salon de mars" },
      fields: { status: constant("prospect") },
      extended: { origin: constant("fair"), seller: { mode: "copy", source: "user.id" } },
    });
    const profiles = await ask<{ id: string }[]>("GET", "/profiles");
    await ask("PUT", `/presets/profiles/${profiles[0]!.id}`, [{ preset_id: fair.id, is_default: false }]);
    await ask("POST", "/environments/batch/close", { name: "Salon" });

    // Chosen, it says what it fills.
    await open(VISITORS);
    await expect(choice(page)).toHaveValue("");
    await expect(choice(page).locator("option").first()).toHaveText("Aucun preset");
    await choice(page).selectOption({ label: "Salon de mars" });
    await expect(line(page, "Origine")).toContainText("Salon");
    await expect(line(page, "Statut")).toContainText("Prospect");
    await expect(line(page, "Commercial")).toContainText("Claire Morvan");
    await expect(line(page, "Commercial")).toContainText("Relu pour la personne qui importe");
    await shot(page, "01-reglage");
    await page.setViewportSize({ width: 390, height: 844 });
    await noWider(page);
    await shot(page, "02-reglage-telephone");
    await page.setViewportSize({ width: 1280, height: 900 });
    await button(page, "Enregistrer et essayer").click();

    await page.getByRole("button", { name: /^2 à créer/ }).click();
    for (const number of [2, 3]) {
      await button(page, `Ouvrir la ligne ${number}`).click();
      await expect(tried(page, "Origine")).toContainText("Salon");
      await expect(tried(page, "Commercial")).toContainText("Claire");
      if (number === 2) await shot(page, "03-apercu");
      await button(page, "Fermer la ligne").click();
    }

    // A column wins, and the screen says so.
    await open(WITH_ORIGIN);
    await choice(page).selectOption({ label: "Salon de mars" });
    await expect(line(page, "Origine")).toContainText("La colonne « Origine » l'emporte");
    await forAll(page).getByLabel("Remplir un autre champ").selectOption({ label: "Statut" });
    await expect(forAll(page).getByLabel("Statut").locator("option").first()).toHaveText("Comme le preset");
    await forAll(page).getByLabel("Statut").selectOption({ label: "Client" });
    await expect(line(page, "Statut")).toContainText("La valeur choisie plus bas l'emporte");
    await shot(page, "04-colonne-qui-gagne");
    await page.getByLabel("Nom de l'import").fill("Origines du site");
    await button(page, "Enregistrer et essayer").click();
    await expect(chip(page, "2 à créer").or(page.getByRole("button", { name: /^2 à créer/ })).first()).toBeVisible();
    const imported = page.url();

    // The page of the presets tells who uses it, before and as it goes.
    await ask("POST", "/environments/batch");
    await page.goto(`${home}/objets/presets`);
    const row = page.getByRole("listitem").filter({ hasText: "Salon de mars" }).last();
    await expect(page.getByText("2 imports", { exact: true })).toBeVisible();
    await expect(row).toBeVisible();
    await shot(page, "05-presets");
    await ask("DELETE", `/presets/${fair.id}`);
    await ask("POST", "/environments/batch/close", { name: "Sans salon" });

    // Once it is gone, the import says so and waits.
    const { imports } = await ask<{ imports: { id: string; name: string }[] }>("GET", "/imports");
    const { id } = imports.find(({ name }) => name === "Origines du site")!;
    await page.goto(imported);
    await page.goto(`${home}/imports/${id}`);
    await expect(page.getByText(/^Le preset de cet import a été supprimé/).first()).toBeVisible();
    await shot(page, "06-import-en-attente");
    await page.getByRole("link", { name: "Régler", exact: true }).click();
    await expect(choice(page)).toHaveValue(fair.id);
    await expect(choice(page).locator("option:checked")).toContainText("Preset supprimé");
    await expect(forAll(page).getByText(/^Le preset de cet import a été supprimé/)).toBeVisible();
    await shot(page, "07-preset-supprime");
    await choice(page).selectOption({ label: "Aucun preset" });
    await expect(choice(page)).toHaveCount(0);
    await button(page, "Enregistrer").click();
    await expect(page.getByText(/^Le preset de cet import a été supprimé/)).toHaveCount(0);
    await page.close();
  });
});
