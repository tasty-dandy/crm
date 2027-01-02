/** The records as the trial of a file shows them, before anything is imported. */
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3206";
const HOME = `http://${ADDRESS}`;
const expect = base.configure({ timeout: 15_000 });
const TITLES = "Code article;Désignation;Famille;Prix HT;En vente depuis;Fournisseur;IBAN;Qualité";
const ROWS = [
  "CH-118;Chaise pliante;Mobilier;149,00;12/01/2026;Atelier Nord;FR7630006000011234567890189;A",
  "TO-310;Table ronde;Meubles;320,00;15/01/2026;Lumen;FR7630006000011234567890189;B",
  "LP-031;Lampe Orme;Luminaires;89,50;20/01/2026;Lumen;;",
  "BA-207;Banc Orme;Jardin;210,00;15/01/2026;Atelier Nord;;",
  "PA-113;Parasol Vela;Luminaires;95,00;20/01/2026;Lumen;;",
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
test.describe("the records are seen as they will be", () => {
  test.describe.configure({ mode: "default" });
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("import_preview", ADDRESS, {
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
      ["grade", "Qualité", "text", { needs_approval: true }],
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
    const column = (name: string, field: string, more: object = {}) => ({
      name, field, clear: false, form: null, words: {}, by: null, ...more,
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
        column("Famille", "extended.category", { words: { Mobilier: "furniture" } }),
        column("Prix HT", "extended.price", { form: "comma" }),
        column("En vente depuis", "extended.since", { form: "day_month_year" }),
        column("Fournisseur", "extended.supplier", { by: "name" }),
        column("IBAN", "extended.iban"),
        column("Qualité", "extended.grade"),
      ],
    });
    return ask;
  }

  const again = /^Relancer avec un fichier/;
  const preview = (page: Page) => page.getByRole("region", { name: "Aperçu des fiches" });
  const rows = (page: Page) => page.getByRole("table", { name: "Aperçu des fiches" }).locator("tbody tr");
  const open = (page: Page, row: number) => button(page, `Ouvrir la ligne ${row}`).click();
  const field = (page: Page, name: string) =>
    preview(page)
      .locator(".import-tried tbody tr")
      .filter({ has: page.getByRole("rowheader", { name: new RegExp(`^${name}( \\(change\\))?$`) }) });
  const look = (page: Page, count: RegExp) => page.getByRole("button", { name: count }).click();

  /** Two products are there, then the file is tried. */
  async function tryAll(page: Page, ask: Awaited<ReturnType<typeof ready>>, home: string) {
    type Found = { items: { id: string; name: string }[] };
    const { items } = await ask<Found>("GET", "/records/shop/supplier");
    const supplier = items.find(({ name }) => name === "Lumen")!.id;
    const iban = "DE89370400440532013000189";
    for (const [name, reference, price] of [["Chaise pliante", "CH-118", 120], ["Parasol Vela", "PA-113", 95]]) {
      const chair = reference === "CH-118";
      const extended = {
        reference, price, supplier,
        category: chair ? "furniture" : "lighting",
        since: chair ? "2026-01-12" : "2026-01-20",
        ...(chair && { iban }),
      };
      await ask("POST", "/records/shop/product", { name, extended });
    }
    await page.goto(`${home}/imports`);
    await pick(page, again, csv(ROWS));
    await expect(page.getByRole("button", { name: /^2 à créer/ })).toBeVisible();
    await expect(chip(page, "1 refusée")).toBeVisible();
  }

  test("opened from their number, then tried again with the same file", async ({ browser }) => {
    test.setTimeout(180_000);
    const company = await norelia();
    const ask = await ready(company);
    const page = await pageOf(browser, company.token);
    const home = `${HOME}/${company.copy.slug}`;
    await tryAll(page, ask, home);
    await shot(page, "01-essai");

    await look(page, /^2 à créer/);
    await expect(rows(page)).toHaveCount(2);
    await expect(rows(page).first()).toContainText("Table ronde");
    await open(page, 3);
    await expect(preview(page).getByRole("heading", { name: "Table ronde, ligne 3" })).toBeFocused();
    await expect(field(page, "Catégorie")).toContainText("Meubles");
    await expect(field(page, "En vente depuis")).toContainText("15 janvier 2026");
    await expect(field(page, "IBAN")).toContainText("•••• 0189");
    await expect(field(page, "Responsable")).toContainText("pas dans le fichier");
    await expect(field(page, "Qualité")).toContainText(/B.*À valider par une autre personne/);
    await shot(page, "02-nouvelle");

    await look(page, /^1 à mettre à jour/);
    await expect(rows(page)).toHaveCount(1);
    await expect(rows(page)).toContainText("4 changements");
    await open(page, 2);
    await expect(field(page, "Prix HT")).toHaveClass("changed");
    await expect(field(page, "Prix HT")).toContainText("120");
    await expect(field(page, "Prix HT")).toContainText("149");
    await expect(field(page, "Fournisseur").getByRole("link", { name: "Atelier Nord" })).toBeVisible();
    await expect(field(page, "IBAN")).toHaveClass("changed");
    await expect(preview(page)).not.toContainText("DE89");
    await expect(field(page, "Catégorie")).not.toHaveClass("changed");
    await expect(field(page, "Qualité")).toHaveText(/Non renseigné.*A.*À valider par une autre personne/);
    await shot(page, "03-changements");

    // By what changes, and by a word that the record has.
    await preview(page).getByRole("combobox").selectOption({ label: "« Prix HT » change (1)" });
    await expect(rows(page)).toHaveCount(1);
    await preview(page).getByRole("combobox").selectOption({ label: "Toutes les fiches" });
    await expect(rows(page)).toHaveCount(4);
    await preview(page).getByRole("searchbox").fill("parasol");
    await expect(rows(page)).toHaveCount(1);
    await expect(rows(page)).toContainText("Aucun changement");
    await shot(page, "04-recherche");

    // The settings open with the file: a column goes elsewhere, and it is tried again.
    await page.getByRole("link", { name: "Revenir au réglage" }).click();
    await expect(page.getByText("catalogue-janvier.csv")).toBeVisible();
    await expect(page.getByText("Chaise pliante").first()).toBeVisible();
    await shot(page, "05-reglage");
    await page.getByRole("table").getByRole("combobox", { name: /Prix HT/ }).first().selectOption({ label: "Ne pas importer" });
    await button(page, "Enregistrer et essayer").click();
    await look(page, /^1 à mettre à jour/);
    await expect(rows(page)).toContainText("3 changements");
    await page.close();
  });

  test("on a phone, and what changed since is told", async ({ browser }) => {
    test.setTimeout(180_000);
    const company = await norelia();
    const ask = await ready(company);
    const page = await pageOf(browser, company.token);
    await page.setViewportSize({ width: 390, height: 844 });
    await tryAll(page, ask, `${HOME}/${company.copy.slug}`);
    await look(page, /^1 à mettre à jour/);
    await noWider(page);
    await shot(page, "06-telephone-liste");
    await open(page, 2);
    await expect(rows(page).first()).toBeHidden();
    await expect(field(page, "Prix HT")).toContainText("149");
    await noWider(page);
    await shot(page, "07-telephone-fiche");
    await button(page, "Fermer la ligne").click();
    await expect(rows(page)).toHaveCount(1);

    type Product = { id: string; name: string; version: number; extended: object };
    const { items } = await ask<{ items: Product[] }>("GET", "/records/shop/product");
    const { id, name, version, extended } = items.find((one) => one.name === "Chaise pliante")!;
    await ask("PUT", `/records/shop/product/${id}`, {
      version,
      record: { name, extended: { ...extended, price: 130 } },
    });
    await page.reload();
    await expect(page.getByText(/1 fiche a été modifiée depuis cet essai/)).toBeVisible();
    await expect(rows(page)).toContainText("Modifiée depuis");
    await shot(page, "08-telephone-modifiee");
    await button(page, "Essayer de nouveau").click();
    await expect(page.getByText(/1 fiche a été modifiée depuis cet essai/)).toBeHidden();
    await page.close();
  });
});
