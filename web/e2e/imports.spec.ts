/** Files of spreadsheets that fill the objects of a company: from their settings to their undoing. */
import { readFileSync } from "node:fs";
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3204";
const HOME = `http://${ADDRESS}`;
const expect = base.configure({ timeout: 15_000 });
const TITLES = "Code article;Désignation;Famille;Prix HT;En vente depuis;Fournisseur";
const PRODUCTS = [
  "CH-118;Chaise Alma;Mobilier;149,00;12/01/2026;Atelier Nord",
  "LP-031;Lampe Orme;Luminaires;89,50;03/02/2026;Lumen",
  "TA-204;Table Brume;Mobilier;1 249,90;31/12/2025;Atelier Nord",
];

const csv = (rows: string[], titles = TITLES, name = "catalogue-janvier.csv") => ({
  name,
  mimeType: "text/csv",
  buffer: Buffer.from(`${[titles, ...rows].join("\n")}\n`),
});
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const goesTo = (page: Page, column: string) => page.getByLabel(new RegExp(`^«\\s${column}\\s» va dans$`));
const chip = (page: Page, text: string) => page.getByRole("main").getByRole("listitem").filter({ hasText: text });

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
// Without a language, the browser drops a name with accents.
test.use({ launchOptions: { env: { ...process.env, LC_ALL: "C.UTF-8" } } });
async function shot(page: Page, name: string, fullPage = true) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage });
}

async function pick(page: Page, name: string | RegExp, file: ReturnType<typeof csv>) {
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name }).click();
  await (await chooser).setFiles(file);
}

// Each one installs its company, in turn at the same address.
test.describe("a file fills the objects of a company", () => {
  test.describe.configure({ mode: "default" });
  let stop: () => Promise<void>;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeEach(async () => {
    git = await startGit();
    stop = await startEmpty("imports", ADDRESS, {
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
  async function ready({ claire, copy }: Norelia, rules = true) {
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
    if (rules) {
      await ask("POST", "/schemas/tables/m_shop.product/duplicate_rules", {
        key: "reference",
        labels: { fr: "Même référence" },
        fields: ["extended.reference"],
        loose: true,
      });
    }
    const steps = [
      {
        key: "waiting",
        labels: { fr: "En attente" },
        transitions: [{ button: { labels: { fr: "Vendre" } }, to: "sold" }],
      },
      { key: "sold", labels: { fr: "En vente" }, transitions: [] },
    ];
    await ask("POST", "/workflows/shop", {
      key: "launch",
      labels: { fr: "Mise en vente" },
      object: "m_shop:product",
      definition: { starts: [{ event: "m_shop:product.created" }], steps },
    });
    await ask("POST", "/environments/batch/close", { name: "Boutique" });
    for (const name of ["Atelier Nord", "Lumen"]) await ask("POST", "/records/shop/supplier", { name });
    return ask;
  }

  type Found = { items: { id: string; name: string; version: string; extended: Record<string, unknown> }[] };

  test("its columns are settled once, tried, imported, then undone", async ({ browser }) => {
    test.setTimeout(180_000);
    const company = await norelia();
    const ask = await ready(company);
    const before = { reference: "TA-204", price: 900 };
    await ask("POST", "/records/shop/product", { name: "Table ancienne", extended: before });
    const page = await pageOf(browser, company.token);
    const home = `${HOME}/${company.copy.slug}`;
    await page.goto(home);
    await page.getByRole("link", { name: "Imports", exact: true }).click();
    await expect(page.getByText("Aucun import pour l'instant")).toBeVisible();
    await page.getByRole("link", { name: "Nouvel import" }).click();
    await page.getByLabel("Nom de l'import").fill("Produits du catalogue");
    await page.getByLabel("Remplit").selectOption("Produits");
    await pick(page, "Choisir un fichier", csv([...PRODUCTS, "TA-9;Table sans jour;Meubles;80;31/02/2026;Inconnu"]));

    // A same name is proposed, and so is how the days are written.
    await expect(goesTo(page, "Prix HT")).toHaveValue("extended.price");
    await expect(goesTo(page, "Fournisseur")).toHaveValue("extended.supplier");
    await expect(goesTo(page, "Désignation")).toHaveValue("");
    await expect(page.getByLabel("Dates écrites")).toHaveValue("day_month_year");
    await expect(page.getByRole("row", { name: /Désignation/ })).toContainText("Chaise Alma");
    await expect(page.getByText("relancer cet import fera des doublons")).toBeVisible();
    await goesTo(page, "Code article").selectOption("Référence");
    await expect(page.getByText(/La règle «\sMême référence\s» de l'objet Produit s'applique/)).toBeVisible();

    // What is required is named.
    await button(page, "Enregistrer et essayer").click();
    await expect(page.getByRole("alert")).toContainText(/Aucune colonne ne remplit ce qui est obligatoire\s: «\sNom\s»/);
    await goesTo(page, "Désignation").selectOption({ value: "name" });
    await goesTo(page, "Famille").selectOption("Catégorie");
    await page.getByRole("combobox", { name: /^«\sMobilier\s» =$/ }).selectOption("Meubles");
    await shot(page, "02-reglage");
    await button(page, "Enregistrer et essayer").click();

    // Nothing is saved, and all is told.
    await expect(page.getByRole("heading", { name: "Essai" })).toBeVisible();
    await expect(chip(page, "2 à créer")).toBeVisible();
    await expect(chip(page, "1 à mettre à jour")).toBeVisible();
    await expect(chip(page, "1 refusée")).toBeVisible();
    await expect(page.getByText(/Le workflow «\sMise en vente\s» démarrera pour 2 fiches/)).toBeVisible();
    const wrong = page.getByRole("table", { name: "Lignes refusées" }).getByRole("row").nth(1);
    await expect(wrong).toContainText("5");
    await expect(wrong).toContainText("En vente depuis");
    await expect(wrong).toContainText("Fournisseur");
    await shot(page, "03-essai");
    expect((await ask<Found>("GET", "/records/shop/product")).items).toHaveLength(1);
    const [file] = await Promise.all([
      page.waitForEvent("download"),
      button(page, "Télécharger les lignes refusées").click(),
    ]);
    expect(file.suggestedFilename()).toBe("catalogue-janvier - lignes refusées.xlsx");
    expect(readFileSync(await file.path()).subarray(0, 2).toString()).toBe("PK");

    await button(page, "Importer").click();
    await expect(page.getByRole("heading", { name: "Ce qui a été importé" })).toBeVisible();
    await expect(chip(page, "2 créées")).toBeVisible();
    await expect(chip(page, "1 mise à jour")).toBeVisible();
    await shot(page, "04-importe");
    const { items } = await ask<Found>("GET", "/records/shop/product?sort=name");
    expect(items.map(({ name }) => name)).toEqual(["Chaise Alma", "Lampe Orme", "Table Brume"]);
    expect(items[2]!.extended).toMatchObject({ category: "furniture", price: 1249.9 });

    // The record says where it comes from, and who did it.
    await page.goto(`${home}/fiches/shop/product/${items[0]!.id}`);
    await expect(page.getByText(/De l'import «\sProduits du catalogue\s»/)).toBeVisible();
    await shot(page, "05-historique");

    // Someone changes one of them: undoing leaves it.
    const lamp = items[1]!;
    const record = { name: "Lampe Orme", extended: { ...lamp.extended, price: 95 } };
    await ask("PUT", `/records/shop/product/${lamp.id}`, { version: lamp.version, record });
    await page.getByRole("link", { name: "Imports", exact: true }).click();
    await expect(page.getByRole("row", { name: /Produits du catalogue/ })).toContainText("par Claire Morvan");
    await shot(page, "01-liste");
    await page.getByRole("link", { name: "Produits du catalogue" }).click();
    const address = `${HOME}/api/v1/imports/produits-du-catalogue`;
    await expect(page.getByLabel("Adresse")).toHaveValue(address);
    await shot(page, "06-import-et-api");
    await button(page, "Annuler cet import").click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("1 fiche créée sera archivée");
    await expect(dialog).toContainText("1 fiche retrouvera ses anciennes valeurs");
    await expect(dialog).toContainText("1 fiche ne sera pas touchée");
    await expect(dialog).toContainText("Lampe Orme");
    await shot(page, "07-annulation", false);
    await dialog.getByRole("button", { name: "Annuler cet import" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText("Annulé", { exact: true })).toBeVisible();
    const left = await ask<Found>("GET", "/records/shop/product?sort=name");
    expect(left.items.map(({ name }) => name)).toEqual(["Lampe Orme", "Table ancienne"]);
    await page.close();
  });

  test("it is run again with nothing to settle, on a phone too", async ({ browser }) => {
    test.setTimeout(180_000);
    const company = await norelia();
    const ask = await ready(company);
    const column = (name: string, field: string, more = {}) => ({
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
      ],
    });
    const page = await pageOf(browser, company.token);
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`${HOME}/${company.copy.slug}/imports`);
    const again = /^Relancer avec un fichier/;
    await expect(page.getByRole("button", { name: again })).toBeVisible();
    await shot(page, "08-telephone-liste");

    // A column that is expected is not there: it is named, and nothing enters.
    await pick(page, again, csv(["CH-1;Chaise"], "Code article;Désignation"));
    await expect(page.getByRole("alert")).toContainText("Famille et Prix HT");
    await pick(page, again, { ...csv([]), name: "vide.csv", buffer: Buffer.from("") });
    await expect(page.getByRole("alert")).toContainText("Ce fichier est vide");

    // A new one is told, then ignored.
    const wrong = "XX-1;;Jardin;abc;;";
    await pick(page, again, csv([...PRODUCTS, wrong]));
    await expect(chip(page, "3 à créer")).toBeVisible();
    await expect(page.getByText(/sont ignorées\s: En vente depuis et Fournisseur/)).toBeVisible();
    await expect(page.getByRole("table", { name: "Lignes refusées" })).toContainText("Jardin");
    await shot(page, "09-telephone-essai");
    const wide = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(wide).toBeLessThanOrEqual(0);
    await button(page, "Importer").click();
    await expect(chip(page, "3 créées")).toBeVisible();

    // What it settles is kept, and a word can be added to it.
    await page.goto(`${HOME}/${company.copy.slug}/imports`);
    await page.getByRole("link", { name: "Produits du catalogue" }).click();
    await page.getByRole("link", { name: "Régler" }).click();
    await expect(page.getByRole("combobox", { name: /^«\sMobilier\s» =$/ })).toHaveValue("furniture");
    await pick(page, "Choisir un fichier", csv([...PRODUCTS, wrong]));
    await page.getByRole("combobox", { name: /^«\sJardin\s» =$/ }).selectOption("Meubles");
    await shot(page, "10-telephone-reglage");
    const over = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(over).toBeLessThanOrEqual(0);
    await button(page, "Enregistrer et essayer").click();
    await expect(chip(page, "3 inchangées")).toBeVisible();
    await page.close();
  });

  test("it needs a right of its own, and says when nothing tells a duplicate", async ({ browser }) => {
    test.setTimeout(180_000);
    const company = await norelia();
    const ask = await ready(company, false);
    await ask("POST", "/environments/batch");
    const records = ["m_shop:product.read", "m_shop:product.write"];
    const without = await member(company, "Hugo", records);
    const allowed = await member(company, "Inès", [...records, "imports.run"]);
    await ask("POST", "/environments/batch/close", { name: "Droits" });
    const hugo = await pageOf(browser, without);
    const home = `${HOME}/${company.copy.slug}`;
    await hugo.goto(`${home}/imports`);
    await expect(hugo.getByText("Vous n'avez pas le droit")).toBeVisible();
    await expect(hugo.getByRole("link", { name: "Imports", exact: true })).toHaveCount(0);
    await hugo.close();

    const ines = await pageOf(browser, allowed);
    await ines.goto(`${home}/imports/nouveau`);
    await expect(ines.getByLabel("Remplit").getByRole("option")).toHaveText(["Produits"]);
    await pick(ines, "Choisir un fichier", csv(PRODUCTS));
    await expect(ines.getByText(/Aucune règle ne dit quand deux fiches/)).toBeVisible();
    await expect(ines.getByText(/Un administrateur peut ajouter une règle/)).toBeVisible();
    await ines.close();

    const claire = await pageOf(browser, company.token);
    await claire.goto(`${home}/imports/nouveau`);
    await claire.getByLabel("Remplit").selectOption("Produits");
    await pick(claire, "Choisir un fichier", csv(PRODUCTS));
    await claire.getByRole("link", { name: /Ajouter une règle/ }).click();
    // What is not saved yet is not lost by mistake.
    await expect(claire.getByRole("dialog")).toBeVisible();
    await claire.close();
  });
});
