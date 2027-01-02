/** The rows that a file refused: explored, corrected, tried again, given up. */
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3205";
const HOME = `http://${ADDRESS}`;
const expect = base.configure({ timeout: 15_000 });
const TITLES = "Code article;Désignation;Famille;Prix HT;En vente depuis;Fournisseur;IBAN";
const ROWS = [
  "CH-118;Chaise Alma;Meubles;149,00;12/01/2026;Atelier Nord;FR7630006000011234567890189",
  "TO-310;Table de jardin;Jardin;320,00;15/01/2026;Atelier Nord;FR7630006000011234567890189",
  "BA-207;Banc Orme;Jardin;210,00;15/01/2026;Atelier Nord;FR7630006000011234567890189",
  "PA-113;Parasol Vela;Jardin;95,00;20/01/2026;Lumen;",
  "XX-900;;Meubles;12,00;20/01/2026;Lumen;",
  "LP-031;Lampe Orme;Luminaires;sur devis;31/02/2026;Lumen;",
];

const csv = (rows: string[], titles = TITLES, name = "catalogue-janvier.csv") => ({
  name,
  mimeType: "text/csv",
  buffer: Buffer.from(`${[titles, ...rows].join("\n")}\n`),
});
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const chip = (page: Page, text: string) => page.getByRole("main").getByRole("listitem").filter({ hasText: text });

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
// Without a language, the browser drops a name with accents.
test.use({ launchOptions: { env: { ...process.env, LC_ALL: "C.UTF-8" } } });
async function shot(page: Page, name: string, fullPage = true) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage });
}

const noWider = async (page: Page) =>
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);

async function pick(page: Page, name: RegExp, file: ReturnType<typeof csv>) {
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name }).click();
  await (await chooser).setFiles(file);
}

// Each one installs its company, in turn at the same address.
test.describe("the rows that a file refused are settled", () => {
  test.describe.configure({ mode: "default" });
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("import_refusals", ADDRESS, {
      CRM_PUBLIC_URL: HOME,
      CRM_SECRET_KEY: "ab".repeat(32),
      CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    });
  });
  test.afterEach(async () => {
    await stop();
    git.stop();
  });
  const { norelia, member, pageOf } = copiesOn(HOME, () => git);
  type Norelia = Awaited<ReturnType<typeof norelia>>;

  /** Products with a reference, a list, a price, a day and a supplier. */
  async function ready({ claire, copy }: Norelia) {
    const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
    await ask("POST", "/environments/batch");
    await ask("POST", "/schemas/modules", { key: "shop", labels: { fr: "Boutique" }, descriptions: {}, needs: [] });
    const objects = "/schemas/modules/shop/objects";
    await ask("POST", objects, { key: "supplier", labels: { fr: "Fournisseur" }, plurals: { fr: "Fournisseurs" } });
    await ask("POST", objects, { key: "product", labels: { fr: "Produit" }, plurals: { fr: "Produits" } });
    const { id } = await ask<{ id: string }>("PUT", "/schemas/tables/m_shop.product");
    const fields: [string, string, string, object?][] = [
      ["reference", "Référence", "text"],
      ["category", "Catégorie", "list", { new_list: { labels: { fr: "Catégories" }, tree: false } }],
      ["price", "Prix HT", "number"],
      ["since", "En vente depuis", "date"],
      ["supplier", "Fournisseur", "link", { target: "m_shop.supplier" }],
      ["iban", "IBAN", "text", { masked: true }],
    ];
    for (const [key, name, type, more] of fields) {
      await ask("POST", `/schemas/${id}/fields`, { key, labels: { fr: name }, type, multiple: false, ...more });
    }
    type List = { key: string; labels: { fr?: string } };
    const lists = await ask<List[]>("GET", "/schemas/lists");
    const categories = lists.find(({ labels }) => labels.fr === "Catégories")!;
    for (const [key, name] of [["furniture", "Meubles"], ["lighting", "Luminaires"]]) {
      const value = { key, labels: { fr: name }, parent_id: null };
      await ask("POST", `/schemas/lists/${categories.key}/values`, value);
    }
    await ask("POST", "/schemas/tables/m_shop.product/duplicate_rules", {
      key: "reference",
      labels: { fr: "Même référence" },
      fields: ["extended.reference"],
      loose: true,
    });
    await ask("POST", "/environments/batch/close", { name: "Boutique" });
    for (const name of ["Atelier Nord", "Lumen"]) await ask("POST", "/records/shop/supplier", { name });
    const column = (name: string, field: string, form: string | null = null) => ({
      name, field, clear: false, form, words: {}, by: null,
    });
    await ask("POST", "/imports", {
      name: "Produits du catalogue",
      object: "m_shop:product",
      sheet: null,
      on_existing: "update",
      version: null,
      columns: [
        column("Code article", "extended.reference"),
        column("Désignation", "name"),
        column("Famille", "extended.category"),
        column("Prix HT", "extended.price", "comma"),
        column("En vente depuis", "extended.since", "day_month_year"),
        column("IBAN", "extended.iban"),
      ],
    });
    /** What someone who has the right does to one of the lists. */
    const garden = async () => {
      await ask("POST", "/environments/batch");
      const value = { key: "garden", labels: { fr: "Jardin" }, parent_id: null };
      await ask("POST", `/schemas/lists/${categories.key}/values`, value);
      await ask("POST", "/environments/batch/close", { name: "Jardin" });
    };
    return { ask, garden };
  }

  type Found = { items: { name: string; extended: Record<string, unknown> }[] };
  const again = /^Relancer avec un fichier/;
  const rows = (page: Page) => page.getByRole("table", { name: "Lignes refusées" }).locator("tbody tr");
  const open = (page: Page, row: number) => button(page, `Ouvrir la ligne ${row}`).click();
  const opened = (page: Page, row: number) => page.getByRole("region", { name: `Ligne ${row}`, exact: true });

  /** The good rows enter: the others wait. */
  async function importAll(page: Page, home: string) {
    await page.goto(`${home}/imports`);
    await pick(page, again, csv(ROWS));
    await expect(chip(page, "5 refusées")).toBeVisible();
    await button(page, "Importer").click();
    await expect(page.getByRole("heading", { name: "Ce qui a été importé" })).toBeVisible();
  }

  test("one by one, by what a word means, or given up", async ({ browser }) => {
    test.setTimeout(180_000);
    const company = await norelia();
    const { ask } = await ready(company);
    const page = await pageOf(browser, company.token);
    const home = `${HOME}/${company.copy.slug}`;
    await importAll(page, home);
    await page.goto(`${home}/imports`);
    await page.getByRole("link", { name: "Produits du catalogue" }).click();
    await shot(page, "01-passages");
    await page.getByRole("link", { name: "5 refusées" }).click();
    await expect(page.getByRole("heading", { name: "5 lignes refusées" })).toBeFocused();
    await expect(rows(page)).toHaveCount(5);

    // The same reason is said once, and a word is found.
    await page.getByRole("button", { name: /^Famille.*3$/ }).click();
    await expect(rows(page)).toHaveCount(3);
    await expect(rows(page).first()).toContainText("Jardin");
    await shot(page, "02-meme-raison");
    await page.getByRole("searchbox", { name: "Chercher dans ces lignes" }).fill("parasol");
    await expect(rows(page)).toHaveCount(1);
    await page.getByRole("searchbox", { name: "Chercher dans ces lignes" }).fill("");
    await expect(rows(page)).toHaveCount(3);

    // One row has a value of its own: the import remembers nothing.
    await open(page, 3);
    const first = opened(page, 3);
    await expect(first.getByRole("textbox", { name: "Désignation" })).toHaveValue("Table de jardin");
    await expect(first.getByRole("combobox", { name: "Famille" })).toHaveAttribute("aria-invalid", "true");
    await expect(first.getByText(/Corrige 3 lignes, avec les lignes 4 et 5/)).toBeVisible();
    await expect(first.getByRole("link", { name: /Ajouter «\sJardin\s» à la liste/ })).toBeVisible();
    await shot(page, "03-ligne");
    await first.getByRole("combobox", { name: "Famille" }).selectOption("Luminaires");
    await button(page, "Corriger et importer").click();
    await expect(page.getByText(/La ligne 3 est importée\s: «\sTable de jardin\s»/)).toBeVisible();
    await expect(page.getByRole("heading", { name: "4 lignes refusées" })).toBeVisible();

    // Said once, for all the rows that have it.
    await open(page, 4);
    await opened(page, 4).getByRole("combobox", { name: /«\sJardin\s» correspond à/ }).selectOption("Meubles");
    await expect(opened(page, 4).getByText(/Corrige 2 lignes, avec la ligne 5/)).toBeVisible();
    await button(page, "Corriger toutes ces lignes").click();
    await expect(page.getByText("2 lignes importées")).toBeVisible();
    await expect(page.getByRole("heading", { name: "2 lignes refusées" })).toBeVisible();
    await shot(page, "04-reessayees");

    // All that is wrong is told, and what is still wrong stays.
    await open(page, 7);
    const last = opened(page, 7);
    await expect(last.locator("tr.wrong")).toHaveCount(2);
    await last.getByRole("textbox", { name: "En vente depuis" }).fill("28/02/2026");
    // It is not lost by mistake.
    await page.getByRole("link", { name: "Imports", exact: true }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Continuer la saisie" }).click();
    await button(page, "Corriger et importer").click();
    await expect(last.getByRole("alert").first()).toContainText("encore refusée");
    await expect(last.locator("tr.wrong")).toHaveCount(1);
    await shot(page, "05-encore-refusee");
    await last.getByRole("textbox", { name: "En vente depuis" }).fill("28/02/2026");
    await last.getByRole("textbox", { name: "Prix HT" }).fill("89,50");
    await button(page, "Corriger et importer").click();
    await expect(page.getByText(/La ligne 7 est importée/)).toBeVisible();

    // The last one is given up: it is still seen.
    await open(page, 6);
    await button(page, "Abandonner la ligne").click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("marquée");
    await dialog.getByRole("button", { name: "Abandonner la ligne" }).click();
    await expect(page.getByRole("heading", { name: "1 ligne abandonnée" })).toBeVisible();
    await open(page, 6);
    await expect(opened(page, 6).getByText("Abandonnée", { exact: true })).toBeVisible();
    await expect(button(page, "Corriger et importer")).toHaveCount(0);
    await shot(page, "06-abandonnee");
    const { items } = await ask<Found>("GET", "/records/shop/product?sort=name");
    expect(items.map(({ name, extended }) => [name, extended["category"]])).toEqual([
      ["Banc Orme", "furniture"],
      ["Chaise Alma", "furniture"],
      ["Lampe Orme", "lighting"],
      ["Parasol Vela", "furniture"],
      ["Table de jardin", "lighting"],
    ]);
    await page.close();
  });

  test("on a phone, once the value is in the list", async ({ browser }) => {
    test.setTimeout(180_000);
    const company = await norelia();
    const { ask, garden } = await ready(company);
    await ask("POST", "/environments/batch");
    const allowed = ["m_shop:product.read", "m_shop:product.write", "imports.run"];
    const ines = await member(company, "Inès", allowed);
    await ask("POST", "/environments/batch/close", { name: "Droits" });
    const page = await pageOf(browser, ines);
    await page.setViewportSize({ width: 390, height: 844 });
    const home = `${HOME}/${company.copy.slug}`;
    await importAll(page, home);
    await noWider(page);
    await shot(page, "07-telephone-refus");

    // Without the right to settle the list, who to ask is told.
    await open(page, 3);
    await expect(rows(page).first()).toBeHidden();
    await expect(opened(page, 3)).toContainText(/Pour ajouter «\sJardin\s» à la liste/);
    await expect(opened(page, 3).getByRole("link")).toHaveCount(0);
    await expect(opened(page, 3).getByRole("textbox", { name: "IBAN" })).toHaveValue("•••• 0189");
    await expect(opened(page, 3).getByText(/Vous n'en voyez que la fin/)).toBeVisible();
    await noWider(page);
    await shot(page, "08-telephone-ligne");
    await button(page, "Fermer la ligne").click();
    await expect(rows(page)).toHaveCount(5);

    await garden();
    const [file] = await Promise.all([
      page.waitForEvent("download"),
      button(page, "Télécharger les refus").click(),
    ]);
    expect(file.suggestedFilename()).toBe("catalogue-janvier - lignes refusées.xlsx");
    await button(page, "Réessayer tous les refus").click();
    await shot(page, "09-telephone-reessayer", false);
    await page.getByRole("dialog").getByRole("button", { name: "Réessayer tous les refus" }).click();
    await expect(page.getByText("3 lignes importées")).toBeVisible();
    await expect(page.getByText("2 encore refusées")).toBeVisible();
    await expect(rows(page)).toHaveCount(2);

    // A more recent file came: what is left of this one is still there.
    const address = page.url();
    await page.goto(`${home}/imports`);
    await pick(page, again, csv([ROWS[0]!.replace("149,00", "159,00")]));
    await button(page, "Importer").click();
    await expect(page.getByRole("heading", { name: "Ce qui a été importé" })).toBeVisible();
    await page.goto(address);
    await expect(page.getByText(/Un fichier plus récent est passé/)).toBeVisible();
    await expect(button(page, "Réessayer tous les refus")).not.toHaveAttribute("aria-disabled");
    await shot(page, "10-telephone-plus-recent");
    await page.close();
  });
});
