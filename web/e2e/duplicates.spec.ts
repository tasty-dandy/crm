import type { Page } from "@playwright/test";
import { expect, nameIt, type Person, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const gridOf = (page: Page) => page.locator(".pg");
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

const rule = (admin: Person, target: string, fields: string[]) =>
  admin.api("POST", `/schemas/tables/${target}/duplicate_rules`, {
    key: "same_one",
    labels: { fr: "Un seul par nom" },
    fields,
    loose: true,
  });

test("a rule is added from the grid of an object, once there is no duplicate", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  await admin.account("Hôtel des Lilas");
  const twice = await admin.account("hotel des lilas");
  await admin.open(page, "objets/account");
  await shows(page, "Comptes");
  await gridOf(page).getByRole("button", { name: /Actions|Menu/ }).first().click();
  await page.getByRole("menuitem", { name: "Nouvelle règle de dédoublonnage" }).click();

  await shows(page, "Nouvelle règle de dédoublonnage");
  await nameIt(page, "Un seul par nom", "One for each name");
  const grid = gridOf(page);
  await expect(grid.getByText("Choisissez d'abord les champs.")).toBeVisible();
  await page.getByLabel("Champ 1", { exact: true }).selectOption("Nom");
  await expect(grid.getByText("2 fiches sont en double.")).toBeVisible();
  await expect(grid.getByRole("link", { name: "Hôtel des Lilas" })).toBeVisible();
  await shot(page, "rule-duplicates");
  await grid.getByRole("button", { name: "Créer la règle" }).click();
  await expect(grid.getByText("Ces réglages ne conviennent pas encore : 2 fiches sont en double.")).toBeVisible();

  // The two are not the same one with their status.
  await grid.getByRole("button", { name: "Ajouter un champ", exact: true }).click();
  await admin.api("POST", `/accounts/${twice.id}/archive`);
  await page.getByLabel("Champ 2", { exact: true }).selectOption("Statut");
  await expect(grid.getByText("Aucun doublon sur 1 fiche.")).toBeVisible();
  await page.getByLabel("Champ 2", { exact: true }).selectOption("Retirer ce champ");
  await expect(page.getByLabel("Champ 2", { exact: true })).toHaveCount(0);
  await grid.getByRole("button", { name: "Créer la règle" }).click();
  await expect(grid.getByText("La règle « Un seul par nom » est créée.")).toBeVisible(SLOW);
  await shot(page, "rule");

  // It is found again in the grid of the object, then goes.
  await admin.open(page, "objets/account");
  await shows(page, "Comptes");
  await grid.getByRole("button", { name: "Un seul par nom" }).click();
  await shows(page, "Un seul par nom");
  await page.getByLabel("Ignorer majuscules, accents et espaces").selectOption("Non");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await grid.getByRole("button", { name: "Supprimer", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer la règle" }).click();
  await expect(grid.getByText("La règle « Un seul par nom » est supprimée.")).toBeVisible(SLOW);
});

test("the same account is refused, and the other one opens beside", async ({
  page,
  context,
  company,
}) => {
  const admin = await company.admin();
  await rule(admin, "accounts", ["name"]);
  await admin.account("Brasserie du Quai");
  await admin.open(page, "comptes/nouveau");
  await page.getByLabel("Nom").fill("BRASSERIE du quai");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("alert")).toContainText(
    "Une autre fiche a déjà la même valeur dans « Nom » : Brasserie du Quai.",
  );
  await shot(page, "refused");
  const opening = context.waitForEvent("page");
  await page.getByRole("link", { name: "Ouvrir cette fiche" }).click();
  await expect((await opening).getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
  await expect(page.getByLabel("Nom")).toHaveValue("BRASSERIE du quai");
});

/** An archived account with a site and an address, then the same one being made. */
async function again(admin: Person, page: Page) {
  const old = await admin.account("Brasserie du Quai", { website: "https://quai.example" });
  await admin.api("POST", `/accounts/${old.id}/addresses`, {
    kind: "billing",
    line1: "4 quai des Brumes",
    line2: null,
    postal_code: "29200",
    city: "Brest",
    country: "FR",
    is_primary: true,
    extended: {},
  });
  await admin.api("POST", `/accounts/${old.id}/archive`);
  await rule(admin, "accounts", ["name"]);
  await admin.open(page, "comptes/nouveau");
  await page.getByLabel("Nom").fill("Brasserie du quai");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  const dialog = page.getByRole("dialog", { name: "Une fiche archivée existe déjà" });
  await expect(dialog).toContainText("Brasserie du Quai, archivée le");
  await expect(dialog).toContainText("par Claire Morvan");
  await expect(dialog.getByRole("button", { name: "La restaurer" })).toBeVisible();
  return { old, dialog };
}

test("a new account takes what the archived one had", async ({ page, company }) => {
  const admin = await company.admin();
  const { dialog } = await again(admin, page);
  await shot(page, "twins");
  await dialog.getByRole("button", { name: "Copier ses informations" }).click();
  await expect(page.getByText("Saisie complétée avec « Brasserie du Quai ».")).toBeVisible();
  await expect(page.getByText("Sera copié aussi : Adresses (1).")).toBeVisible();
  await expect(page.getByLabel("Nom")).toHaveValue("Brasserie du quai");
  await expect(page.getByLabel("Site web")).toHaveValue("https://quai.example");
  await shot(page, "copied");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du quai", exact: true })).toBeVisible();
  await expect(page.getByText("4 quai des Brumes").first()).toBeVisible();
});

test("the archived account comes back instead, or stays there", async ({ page, company }) => {
  const admin = await company.admin();
  const { old, dialog } = await again(admin, page);
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await expect(page.getByLabel("Nom")).toHaveValue("Brasserie du quai");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await dialog.getByRole("button", { name: "La restaurer" }).click();
  const sure = page.getByRole("dialog", { name: "Restaurer l'ancienne fiche ?" });
  await sure.getByRole("button", { name: "La restaurer" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai", exact: true })).toBeVisible();
  await expect(page).toHaveURL(new RegExp(`comptes/${old.id}$`));

  // Another one took its place meanwhile.
  await admin.api("POST", `/accounts/${old.id}/archive`);
  await admin.open(page, "comptes/nouveau");
  await page.getByLabel("Nom").fill("Brasserie du quai");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await dialog.getByRole("button", { name: "Créer quand même" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du quai", exact: true })).toBeVisible();
  await admin.open(page, `comptes/${old.id}`);
  await page.getByRole("button", { name: "Restaurer" }).click();
  await expect(page.getByText("Cette fiche ne peut pas être restaurée.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Ouvrir cette fiche" })).toBeVisible();
  await shot(page, "not-restored");
});

test("a contact is completed with the e-mails of the archived one", async ({ page, company }) => {
  const admin = await company.admin();
  const old = await admin.api("POST", "/contacts", {
    contact: { first_name: "Paul", last_name: "Renaud", assigned_user_id: null, extended: {} },
    emails: [{ kind: "work", value: "paul@quai.example", extended: {} }],
    phones: [],
    account: null,
  });
  await admin.api("POST", `/contacts/${old.id}/archive`);
  await rule(admin, "contacts", ["last_name"]);
  await admin.open(page, "contacts/nouveau");
  await page.getByLabel("Nom", { exact: true }).fill("Renaud");
  await page.getByRole("button", { name: "Créer le contact" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Copier ses informations" }).click();
  await expect(page.getByLabel("Prénom")).toHaveValue("Paul");
  await page.getByRole("button", { name: "Créer le contact" }).click();
  await expect(page.getByRole("heading", { name: "Paul Renaud" })).toBeVisible();
  await expect(page.getByText("paul@quai.example").first()).toBeVisible();
});
