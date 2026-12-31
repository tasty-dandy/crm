import type { Page } from "@playwright/test";
import { type Company, expect, type Person, test } from "./company.ts";
import {
  card,
  count,
  customize,
  grid,
  grip,
  type Json,
  layoutOf,
  line,
  loaded,
  placed,
  press,
  save,
  saved,
  section,
  set,
  SLOW,
  subject,
  supplied,
  widget,
} from "./screens.ts";

const LAYOUT = "/widgets/screens/contact/layout";
const PAGE = "Fiche d'un contact";
const pages = (page: Page) => page.getByRole("navigation", { name: "Ses pages" });
/** The titles of the cards of a page, in order. */
const titles = (page: Page) => page.locator(".arranged h2");

async function person(claire: Person, first_name: string, last_name: string, more: Json = {}) {
  return claire.api("POST", "/contacts", { contact: { first_name, last_name }, ...more });
}

/** Louise in one account, Hugo in none, and a widget that counts the accounts of a contact. */
async function known(company: Company) {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await claire.account("Hôtel des Dunes");
  const louise = await person(claire, "Louise", "Bertin", {
    account: { account_id: quai.id, job_title: "Gérante" },
  });
  await claire.api("POST", `/contacts/${louise.id}/emails`, {
    kind: "work",
    value: "louise@quai.example",
  });
  const hugo = await person(claire, "Hugo", "Denis");
  await widget(claire, "Comptes suivis", "number", "account", { places: { value: count } });
  return { claire, louise, hugo };
}

/** From « Modules ». */
async function fromModules(claire: Person, page: Page) {
  await claire.open(page, "objets/account");
  await pages(page).getByRole("link", { name: PAGE }).click(SLOW);
  await expect(subject(page)).toHaveText(PAGE, SLOW);
}

test("la fiche d'un contact se compose depuis « Modules », pour tous les contacts", async ({
  company,
  page,
}) => {
  const { claire, louise, hugo } = await known(company);
  await claire.open(page, "objets/account");
  await expect(pages(page).getByRole("link")).toHaveText(
    [/^Fiche d'un compte\s*de départ$/, /^Fiche d'un contact\s*de départ$/, /Nouveau module/],
    SLOW,
  );
  await expect(pages(page)).toContainText("Une nouvelle page se crée dans un module de Norélia.");
  await pages(page).getByRole("link", { name: PAGE }).click();
  await expect(subject(page)).toHaveText(PAGE, SLOW);
  await expect(grid(page)).toContainText("Page du module de base");
  await expect(grid(page)).toContainText("Un contact");
  await expect(grid(page)).toContainText("elle se compose, mais ne se supprime pas");
  await expect(grid(page)).toContainText("Les rôles qui ont le droit de voir les contacts.");
  await expect(grid(page)).toContainText("C'est la fiche de départ.");
  // It cannot be deleted, nor given to some roles only.
  await expect(grid(page).getByRole("button", { name: /Supprimer/ })).toHaveCount(0);
  await expect(grid(page).getByRole("checkbox")).toHaveCount(0);

  // The example changes.
  const example = page.getByLabel("Voir avec");
  await example.selectOption("Louise Bertin");
  await expect(page.locator(".arrange-top")).toContainText("Louise Bertin");
  await expect(page.locator(".arrange")).toContainText("louise@quai.example");
  await example.selectOption("Hugo Denis");
  await expect(page.locator(".arrange-top")).toContainText("Hugo Denis");
  await expect(page.locator(".arrange")).not.toContainText("louise@quai.example");
  await example.selectOption("Louise Bertin");

  await press(page, "Ajouter une section");
  await line(page, "Nom").fill("Suivi");
  await press(grid(page), "Widget");
  await page.getByRole("radio", { name: "Comptes suivis Chiffre" }).check();
  await press(grid(page), "Ajouter à la fiche");
  await expect(grid(page).getByRole("button", { name: "Contact › Comptes" })).toBeVisible();
  await expect(card(page, "Comptes suivis")).toContainText("1");
  await save(page);
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect(subject(page)).toHaveText(PAGE);
  await expect(grid(page)).toContainText("Changée par");
  await expect(pages(page).getByRole("link", { name: PAGE })).toContainText("modifiée");
  await expect(pages(page).getByRole("link", { name: "Fiche d'un compte" })).toContainText(
    "de départ",
  );

  for (const [contact, accounts] of [
    [louise, "1"],
    [hugo, "0"],
  ] as const) {
    await claire.open(page, `contacts/${contact.id}`);
    await loaded(page);
    await expect(card(page, "Comptes suivis")).toContainText(accounts);
  }

  // As it came, for everyone.
  await fromModules(claire, page);
  await press(page, "Revenir à la fiche de départ");
  await press(page.getByRole("dialog"), "Revenir à la fiche de départ");
  await expect(page.getByText("La fiche a repris son rangement d'origine.")).toBeVisible(SLOW);
  await expect(pages(page).getByRole("link", { name: PAGE })).toContainText("de départ");
  await claire.open(page, `contacts/${louise.id}`);
  await loaded(page);
  await expect(card(page, "Comptes suivis")).toHaveCount(0);

  // A new page is made in a module of the company.
  await claire.open(page, "objets/account");
  await pages(page).getByRole("link", { name: "Nouveau module" }).click(SLOW);
  await expect(subject(page)).toHaveText("Nouveau module", SLOW);
});

test("sans composition, la fiche d'un contact garde son ordre", async ({ company, page }) => {
  const { claire, louise } = await known(company);
  await claire.open(page, `contacts/${louise.id}`);
  await loaded(page);
  await expect(titles(page)).toHaveText(["Coordonnées", "Comptes", /Propriétés/, /Responsable/, "Historique"]);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Louise Bertin");
});

test("tout se déplace, se retire et se remet, puis sert encore", async ({ company, page }) => {
  const { claire, louise } = await known(company);
  await claire.open(page, `contacts/${louise.id}`);
  await loaded(page);
  await customize(page);
  await expect(page.getByLabel("Voir avec")).toHaveValue(louise.id);

  // By keyboard: the accounts come first.
  await grip(page, "Comptes").focus();
  await page.keyboard.press("ArrowUp");
  await expect(grip(page, "Comptes")).toBeFocused();
  // Each of them goes, then one comes back.
  for (const name of ["Coordonnées", "Champs ajoutés", "Responsable", "Historique"]) {
    await set(page, name);
    await press(grid(page), "Retirer");
    await expect(page.locator(".arrange").getByRole("button", { name: `Régler « ${name} »` })).toHaveCount(0);
  }
  await saved(page);
  // Back on this contact.
  await expect(page).toHaveURL(new RegExp(`/contacts/${louise.id}$`));
  await expect(titles(page)).toHaveText(["Comptes"]);

  await customize(page);
  await press(page, "Ajouter une section");
  await press(grid(page), "Widget");
  await page.getByRole("radio", { name: /^Coordonnées/ }).check();
  await press(grid(page), "Ajouter à la fiche");
  await saved(page);
  await expect(titles(page)).toHaveText(["Comptes", "Coordonnées"]);

  // They still change what they show.
  const dialog = page.getByRole("dialog");
  await press(page, "Ajouter un téléphone");
  await dialog.getByLabel("Téléphone", { exact: true }).fill("01 02 03 04 05");
  await dialog.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(page.getByRole("link", { name: "01 02 03 04 05" })).toBeVisible();
  await press(page, "Ajouter un compte");
  await dialog.getByRole("button", { name: "Hôtel des Dunes" }).click();
  await dialog.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(page.getByRole("link", { name: "Hôtel des Dunes" })).toBeVisible();
  await press(page, "Retirer Hôtel des Dunes");
  await press(dialog, "Retirer le lien");
  await expect(page.getByRole("link", { name: "Hôtel des Dunes" })).toHaveCount(0);
});

test("chacun ne voit et ne change que ce qu'il peut", async ({
  company,
  page,
  browser,
  baseURL,
}) => {
  const { claire, louise } = await known(company);
  const content = [placed("comptes_suivis", ["accounts"]), supplied("contacts.reaches")];
  await claire.api("PUT", LAYOUT, layoutOf([section("main", "full", content)]));
  const paul = await company.member(claire, "Paul Renaud", ["contacts.read"]);
  await paul.open(page, `contacts/${louise.id}`);
  await loaded(page);
  await expect(page.getByRole("link", { name: "louise@quai.example" })).toBeVisible();
  await expect(card(page, "Comptes suivis")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Comptes", exact: true })).toHaveCount(0);
  await expect(page.getByText("Personnaliser la fiche")).toHaveCount(0);
  await page.goto(`/${company.slug}/personnaliser/contact/${louise.id}`);
  await expect(page.getByText("Lecture seule").first()).toBeVisible(SLOW);
  await expect(page.locator(".arrange-bar")).toHaveCount(0);

  // Hugo composes the page without the right to see accounts: he is told so.
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const other = await context.newPage();
  const hugo = await company.member(claire, "Hugo Petit", ["contacts.read", "schemas.write"]);
  await hugo.open(other, `contacts/${louise.id}`);
  await loaded(other);
  await customize(other);
  const accounts = other.locator(".arrange-widget").filter({
    has: other.getByRole("heading", { name: "Comptes", exact: true }),
  });
  await expect(accounts).not.toContainText("Brasserie du Quai");
  await context.close();
});

test("deux personnes composent la fiche d'un contact sans s'écraser", async ({
  company,
  page,
  browser,
  baseURL,
}) => {
  const { claire, louise } = await known(company);
  const paul = await company.member(claire, "Paul Renaud", ["contacts.read", "schemas.write"]);
  await claire.open(page, `contacts/${louise.id}`);
  await loaded(page);
  await customize(page);
  await press(page, "Ajouter une section");
  await line(page, "Nom").fill("À moi");

  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const other = await context.newPage();
  await paul.open(other, `contacts/${louise.id}`);
  await loaded(other);
  await customize(other);
  await press(other, "Ajouter une section");
  await line(other, "Nom").fill("De Paul");
  await saved(other);
  await context.close();

  await save(page);
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Paul Renaud vient de changer cette fiche");
  await press(dialog, "Voir sa version");
  await expect(
    page.locator(".arrange").getByRole("button", { name: "Régler « De Paul »" }),
  ).toBeVisible(SLOW);
});

test("réglages verrouillés, la page se lit", async ({ company, page }) => {
  const { claire, louise } = await known(company);
  await claire.api("PUT", LAYOUT, layoutOf([section("main", "full", [placed("comptes_suivis", ["accounts"])])]));
  company.sql("UPDATE kernel.settings_lock SET locked = true");
  await claire.open(page, "objets/account");
  await expect(pages(page).getByRole("link")).toHaveText([/Fiche d'un compte/, /Fiche d'un contact/], SLOW);
  await pages(page).getByRole("link", { name: PAGE }).click();
  await expect(subject(page)).toHaveText(PAGE, SLOW);
  await expect(grid(page)).toContainText(
    "Une fiche se compose dans un environnement de test, puis s'applique en production.",
  );
  await page.getByLabel("Voir avec").selectOption("Louise Bertin");
  await expect(card(page, "Comptes suivis")).toContainText("1", SLOW);
  await expect(page.getByRole("link", { name: "louise@quai.example" })).toBeVisible();
  // Nothing is composed there, nor changed in its cards.
  await expect(page.locator(".arrange-bar")).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^(Régler|Déplacer|Ajouter|Retirer)/ })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Revenir à la fiche de départ" })).toHaveCount(0);
  await grid(page).getByRole("link", { name: "Voir les environnements" }).click();
  await expect(page).toHaveURL(/reglages\/environnements$/);
  // From the page itself too.
  await claire.open(page, `contacts/${louise.id}`);
  await loaded(page);
  await expect(page.getByRole("button", { name: "Personnaliser la fiche" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
});

test("sans contact, la composition s'ouvre et dit quoi faire", async ({ company, page }) => {
  const claire = await company.admin();
  await fromModules(claire, page);
  await expect(page.getByText("Créez un contact pour voir la fiche avec de vraies données.")).toHaveCount(1);
  for (const name of ["Coordonnées", "Comptes", "Champs ajoutés", "Responsable", "Historique"]) {
    await expect(page.locator(".arrange-widget").getByRole("heading", { name, exact: true })).toBeVisible();
  }
  await set(page, "Historique");
  await press(grid(page), "Retirer");
  await save(page);
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  const { id } = await person(claire, "Louise", "Bertin");
  await claire.open(page, `contacts/${id}`);
  await loaded(page);
  await expect(page.getByRole("heading", { name: "Historique" })).toHaveCount(0);
});

test("la fiche d'un contact se compose au téléphone et au clavier", async ({ company, page }) => {
  const { claire, louise } = await known(company);
  await page.setViewportSize({ width: 390, height: 844 });
  const fits = () =>
    expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth - innerWidth))
      .toBeLessThanOrEqual(0);
  await claire.open(page, "objets/account");
  await pages(page).getByRole("link", { name: PAGE }).focus(SLOW);
  await fits();
  await page.keyboard.press("Enter");
  await expect(subject(page)).toHaveText(PAGE, SLOW);
  await fits();
  await page.getByRole("button", { name: "Ajouter une section" }).focus();
  await page.keyboard.press("Enter");
  await expect(subject(page)).toHaveText("Section sans nom");
  await grip(page, "Historique").focus();
  await page.keyboard.press("ArrowUp");
  await expect(grip(page, "Historique")).toBeFocused();
  await page.locator(".arrange-bar").getByRole("button", { name: "Enregistrer" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  const layout = await claire.api<{ version: string | null }>("GET", LAYOUT);
  expect(layout.version).not.toBeNull();
  await claire.open(page, `contacts/${louise.id}`);
  await loaded(page);
  await fits();
});
