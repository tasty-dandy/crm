import type { Page } from "@playwright/test";
import { expect, nameIt, test, act } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3128";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("links", ADDRESS, {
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

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });

/** Any module reaches them. */
const PEOPLE = ["Membre de l'entreprise", "Équipe"];

test("a field of an object leads to the records of another one", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", { key: "sales", labels: { fr: "Ventes" }, descriptions: {}, needs: [] });
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "opportunity",
    labels: { fr: "Opportunité" },
    plurals: { fr: "Opportunités" },
  });
  const reader = await member(all, "Inès", ["m_sales:opportunity.read", "m_sales:opportunity.write"]);
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);

  // Someone forgot what the module needs: only its own object is offered.
  await page.goto(`${recette}/objets/m_sales%3Aopportunity`);
  await shows(page, "Opportunités");
  await act(page, "Ajouter un champ");
  await shows(page, "Nouveau champ");
  await nameIt(page, "Compte", "Account");
  await typed(page, "Type").selectOption("Lien vers un objet");
  await expect(typed(page, "Vers").locator("option")).toHaveText([
    "Choisir",
    "Opportunité",
    ...PEOPLE,
  ]);
  await expect(typed(page, "Plusieurs valeurs")).toHaveCount(0);
  await expect(gridOf(page).getByText("Un objet manque ?")).toBeVisible();
  await button(page, "Choisir les modules nécessaires").click();
  await shows(page, "Choisir les modules nécessaires");
  // Given up: what was typed is still there.
  await button(page, "Annuler").click();
  await shows(page, "Nouveau champ");
  await expect(typed(page, "Nom")).toHaveValue("Compte");
  await expect(typed(page, "Type")).toHaveValue("link");
  await button(page, "Choisir les modules nécessaires").click();
  await gridOf(page).getByRole("checkbox", { name: "Module de base", exact: true }).check();
  await page.getByRole("button", { name: "Enregistrer et revenir au champ", exact: true }).click();
  await shows(page, "Nouveau champ");
  await expect(gridOf(page).getByText("Les modules nécessaires sont enregistrés.")).toBeVisible();
  await expect(typed(page, "Nom en anglais")).toHaveValue("Account");
  await expect(typed(page, "Vers").locator("optgroup")).toHaveCount(2);
  // One has to be chosen.
  await button(page, "Créer le champ").click();
  await expect(typed(page, "Vers")).toHaveAttribute("aria-invalid", "true");
  // The diagram does not have it yet: it comes for the time of the choice.
  const accounts = page.getByRole("button", { name: "Comptes, objet, d'un autre module" });
  await expect(accounts).toHaveCount(0);
  await button(page, "Choisir dans le diagramme").click();
  await accounts.click();
  await expect(typed(page, "Vers")).toHaveValue("accounts");
  await expect(accounts).toHaveCount(0);
  await typed(page, "Obligatoire").selectOption("Oui");
  await button(page, "Créer le champ").click();
  await expect(gridOf(page).getByText("Le champ « Compte » est créé.")).toBeVisible(SLOW);

  const schemas = await inCopy<{ fields: { id: string; key: string }[] }[]>("GET", "/schemas");
  const link = schemas.flatMap(({ fields }) => fields).find(({ key }) => key === "account")!;

  // The diagram: an account is that of another module, and is not changed from here.
  await page.goto(`${recette}/objets/m_sales%3Aopportunity`);
  await shows(page, "Opportunités");
  await expect(page.locator(".dg-table.dg-dotted")).toHaveCount(1);
  await expect(page.locator(".dg-end")).toHaveText(["n", "1"]);
  await page.getByRole("button", { name: "Comptes, objet, d'un autre module" }).click();
  await shows(page, "Comptes");
  await expect(gridOf(page).getByText("Cet objet vient d'un autre module")).toBeVisible();
  await expect(button(page, "Ajouter un champ")).toHaveCount(0);
  await gridOf(page).getByRole("link", { name: "Ouvrir Comptes" }).click();
  await expect(button(page, "Actions")).toBeVisible(SLOW);
  // There is something to save only once it is changed, and until it is saved.
  await act(page, "Ajouter un champ");
  await nameIt(page, "Parrain", "Sponsor");
  await button(page, "Créer le champ").click();
  await expect(gridOf(page).getByText("Le champ « Parrain » est créé.")).toBeVisible(SLOW);
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  const saved = page.getByRole("button", { name: "Enregistré", exact: true });
  await expect(saved).toBeDisabled();
  await typed(page, "Type").selectOption("Lien vers un objet");
  // Chosen in the list after all: nothing waits for the diagram any more.
  await button(page, "Choisir dans le diagramme").click();
  await expect(page.getByText("Cliquez dans le diagramme sur l'objet")).toBeVisible();
  await typed(page, "Vers").selectOption("Compte");
  await expect(page.getByText("Cliquez dans le diagramme sur l'objet")).toHaveCount(0);
  await expect(save).toBeEnabled();
  await save.click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect(saved).toBeDisabled();
  await button(page, "Supprimer").click();
  await page.getByRole("button", { name: "Supprimer le champ" }).click();
  await expect(gridOf(page).getByText("Le champ « Parrain » est supprimé.")).toBeVisible(SLOW);
  // The objects of the base module only lead to each other.
  await act(page, "Ajouter un champ");
  await shows(page, "Nouveau champ");
  await typed(page, "Type").selectOption("Lien vers un objet");
  await expect(typed(page, "Vers").locator("option")).toHaveText([
    "Choisir",
    "Compte",
    "Contact",
    ...PEOPLE,
  ]);
  await expect(button(page, "Choisir les modules nécessaires")).toHaveCount(0);

  // What the module uses, and what keeps the base module ticked.
  await page.goto(`${recette}/objets/nos-modules/sales`);
  await shows(page, "Ventes");
  await expect(button(page, "Comptes Champ « Compte » (Opportunité)")).toBeVisible();
  await expect(button(page, "Contacts Rien")).toBeVisible();
  await gridOf(page).getByRole("checkbox", { name: "Module de base", exact: true }).uncheck();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("le champ « Compte »")).toBeVisible();
  await page.goto("about:blank");
  await inCopy("POST", "/environments/batch/close", { name: "Ventes" });

  const account = (name: string) =>
    inCopy<{ id: string }>("POST", "/accounts", { name, status: "customer" });
  const durand = await account("Aciéries Durand");
  await account("Boulangerie Petit");

  // Found by its name.
  await page.goto(`${recette}/fiches/sales/opportunity/nouveau`);
  await page.getByLabel("Nom", { exact: true }).fill("Refonte du site", SLOW);
  const box = page.getByRole("group", { name: /^Compte/ });
  await box.getByLabel("Rechercher dans « Comptes »").fill("zzz");
  await expect(box.getByText("Aucune fiche ne correspond.")).toBeVisible();
  await box.getByLabel("Rechercher dans « Comptes »").fill("durand");
  await expect(box.getByRole("listitem")).toHaveCount(1);
  await box.getByRole("button", { name: "Aciéries Durand" }).click();
  await expect(box.getByRole("button", { name: "Changer" })).toBeFocused();
  await page.locator("main form button[type=submit]").click();
  await expect(page.getByRole("heading", { name: "Refonte du site", exact: true })).toBeVisible();
  const deal = page.url();

  // Its name opens it, from the record as from the list.
  await page.getByRole("link", { name: "Aciéries Durand" }).click();
  await expect(page).toHaveURL(`${recette}/comptes/${durand.id}`);
  await page.goto(`${recette}/fiches/sales/opportunity`);
  await page.getByRole("row", { name: /Refonte du site/ }).getByRole("link", { name: "Aciéries Durand" }).click(SLOW);
  await expect(page).toHaveURL(`${recette}/comptes/${durand.id}`);

  // Changed on a phone, by keyboard: the history has the names.
  const phone = await pageOf(browser, all.token);
  await phone.setViewportSize({ width: 390, height: 844 });
  await phone.goto(`${deal}/modifier`);
  const its = phone.getByRole("group", { name: /^Compte/ });
  await its.getByRole("button", { name: "Changer" }).focus(SLOW);
  await phone.keyboard.press("Enter");
  await expect(its.getByRole("searchbox")).toBeFocused();
  await phone.keyboard.type("petit");
  await expect(its.getByRole("listitem")).toHaveCount(1);
  await its.getByRole("button", { name: "Boulangerie Petit" }).focus();
  await phone.keyboard.press("Enter");
  await expect(its.getByRole("button", { name: "Changer" })).toBeFocused();
  await expect
    .poll(() => phone.evaluate(() => document.documentElement.scrollWidth - innerWidth))
    .toBeLessThanOrEqual(0);
  await phone.locator("main form button[type=submit]").click();
  await expect(phone.getByText("Compte : Aciéries Durand → Boulangerie Petit")).toBeVisible();
  await phone.close();

  // Archived: still told, not offered any more.
  const petit = (await inCopy<{ items: { id: string }[] }>("GET", "/accounts?search=petit")).items[0]!;
  await inCopy("POST", `/accounts/${petit.id}/archive`);
  await page.goto(deal);
  await expect(page.getByRole("link", { name: "Boulangerie Petit (archivé)" })).toBeVisible(SLOW);
  await page.goto(`${deal}/modifier`);
  await expect(box.getByText("Archivé", { exact: true })).toBeVisible(SLOW);
  await box.getByRole("button", { name: "Changer" }).click();
  await expect(box.getByRole("listitem")).toHaveCount(1);
  await expect(box.getByRole("listitem")).toHaveText("Aciéries Durand");
  await page.close();

  // Who cannot see accounts learns no name, and finds none.
  const ines = await pageOf(browser, reader);
  await ines.goto(deal);
  await expect(ines.getByText("Fiche que vous ne pouvez pas voir").first()).toBeVisible(SLOW);
  await expect(ines.getByText("Boulangerie Petit")).toHaveCount(0);
  await expect(ines.getByText("Aciéries Durand")).toHaveCount(0);
  await ines.goto(`${deal}/modifier`);
  await ines.getByRole("button", { name: "Changer" }).click(SLOW);
  await expect(ines.getByText("Aucune fiche ne correspond.")).toBeVisible();
  await ines.close();

  // Only some accounts can be chosen: the guard is made on the way, from the link itself.
  await inCopy("POST", "/environments/batch");
  const wide = await pageOf(browser, all.token);
  await wide.goto(`${recette}/objets/m_sales%3Aopportunity/liaisons/${link.id}`);
  await shows(wide, "Opportunités → Comptes");
  await expect(wide.getByRole("button", { name: "Enregistré", exact: true })).toBeDisabled();
  await gridOf(wide).getByRole("button", { name: "Nouveau guard" }).first().click();
  await nameIt(wide, "Prospect");
  await wide.getByRole("button", { name: "Condition sur : compte" }).click();
  await wide.getByLabel("Information", { exact: true }).selectOption("Statut");
  await wide.getByLabel("Valeur", { exact: true }).selectOption("Prospect");
  await wide.getByRole("button", { name: "Créer et revenir" }).click();
  await shows(wide, "Opportunités → Comptes");
  await expect(typed(wide, "Contrainte")).toHaveValue("prospect");
  await expect(typed(wide, "Filtre de recherche")).toHaveValue("");
  // Leaving can save it, and goes on.
  await button(wide, "Ouvrir Comptes").click();
  const leaving = wide.getByRole("dialog");
  await leaving.getByRole("button", { name: "Enregistrer et quitter" }).click();
  await shows(wide, "Comptes");
  await wide.goBack();
  await expect(typed(wide, "Contrainte")).toHaveValue("prospect", SLOW);
  await inCopy("POST", "/environments/batch/close", { name: "Prospects" });
  await inCopy("POST", "/accounts", { name: "Atelier Morel", status: "prospect" });

  // The constraint refuses, even an account that was there already.
  await wide.goto(`${deal}/modifier`);
  await wide.getByLabel("Nom", { exact: true }).fill("Refonte complète", SLOW);
  await wide.locator("main form button[type=submit]").click();
  await expect(wide.getByText("Cette fiche ne remplit pas « Prospect ».").first()).toBeVisible();
  await inCopy("POST", "/environments/batch");
  await wide.goto(`${recette}/objets/m_sales%3Aopportunity/liaisons/${link.id}`);
  await button(wide, "Compte").click(SLOW);
  await shows(wide, "Compte");
  await typed(wide, "Contrainte").selectOption("Aucune", SLOW);
  await typed(wide, "Filtre de recherche").selectOption("Prospect");
  await wide.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(wide).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await inCopy("POST", "/environments/batch/close", { name: "Recherche" });

  // The filter only changes what is offered.
  await wide.goto(`${deal}/modifier`);
  await wide.getByLabel("Nom", { exact: true }).fill("Refonte complète", SLOW);
  const offered = wide.getByRole("group", { name: /^Compte/ });
  await offered.getByRole("button", { name: "Changer" }).click();
  await expect(offered.getByRole("listitem")).toHaveText(["Atelier Morel"]);
  await offered.getByRole("button", { name: "Atelier Morel" }).click();
  await wide.locator("main form button[type=submit]").click();
  await expect(wide.getByRole("link", { name: "Atelier Morel" })).toBeVisible();

  // What comes with a module leads to what does too.
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules/sales/objects", {
    key: "offer",
    labels: { fr: "Offre" },
    plurals: { fr: "Offres" },
  });
  const { id } = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_sales.offer");
  const field = (key: string, name: string, target: string) =>
    inCopy("POST", `/schemas/${id}/fields`, { key, labels: { fr: name }, type: "link", target, required: true, multiple: false });
  await field("replaces", "Remplace", "m_sales.offer");
  await field("account", "Compte", "accounts");
  const add = async (name: string) => {
    await wide.goto(`${recette}/objets/m_sales%3Aoffer/donnees`);
    await wide.getByRole("link", { name: "＋ Ajouter une donnée" }).click(SLOW);
    await shows(wide, "Ajouter une donnée");
    await typed(wide, "Nom").fill(name);
    await expect(gridOf(wide).getByRole("group", { name: /^Compte/ })).toHaveCount(0);
  };
  await add("Audit");
  await expect(gridOf(wide).getByText("Aucune donnée livrée ne correspond.")).toBeVisible();
  await button(wide, "Ajouter").last().click();
  await shows(wide, "Audit");
  await add("Audit complet");
  await gridOf(wide).getByRole("listitem").getByRole("button", { name: "Audit" }).click();
  await button(wide, "Ajouter").last().click();
  await shows(wide, "Audit complet");
  await expect(gridOf(wide).getByRole("button", { name: "Changer" })).toBeVisible();
  await expect(gridOf(wide).getByRole("group", { name: /^Remplace/ })).toContainText("Audit");
  await wide.close();
});
