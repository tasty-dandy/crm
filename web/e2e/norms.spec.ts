import type { Page } from "@playwright/test";
import { addProperty, expect, nameIt, type Person, test } from "./company.ts";
import { opened } from "./families.ts";

const REFUSED = "Le numéro s'écrit CT, l'année, puis 4 chiffres.";
const CONTRACT = {
  labels: { fr: "Numéro de contrat" },
  pattern: "CT-[0-9]{4}-[0-9]{4}",
  example: "CT-2026-0042",
  messages: { fr: REFUSED },
};
const REFERENCE = { key: "reference", labels: { fr: "Référence contrat" }, type: "text" };

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });

/** The norm, on a new field of the accounts. */
async function normed(admin: Person, more: { required?: boolean } = {}) {
  const { key } = await admin.api<{ key: string }>("POST", "/schemas/norms", CONTRACT);
  const field = await addProperty(admin, { ...REFERENCE, norm: key, ...more });
  return { key, field: field.id };
}

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };

async function openGrid(admin: Person, page: Page, path: string) {
  await admin.open(page, path);
  await expect(gridOf(page).getByRole("heading").first()).toBeVisible(SLOW);
}

/** Waits for the grid with this title. */
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);

const fieldPath = (id: string) => `objets/account/tables/accounts.accounts/champs/${id}`;

test("a norm made from a field that is not saved yet", async ({ page, company }) => {
  const admin = await company.admin();
  await openGrid(admin, page, "objets/account/tables/accounts.accounts/nouveau-champ");
  const grid = gridOf(page);
  await shows(page, "Nouveau champ");
  await nameIt(page, "Référence contrat", "Contract reference");
  const norm = page.getByLabel("Norme", { exact: true });
  await expect(norm.getByRole("option")).toHaveText([
    "Aucune",
    "Adresse web",
    "E-mail",
    "IBAN",
    "Numéro de TVA européen",
    "SIREN",
    "SIRET",
    "＋ Nouvelle norme",
  ]);
  await norm.selectOption("＋ Nouvelle norme");
  await shows(page, "Nouvelle norme");
  await expect(grid.getByText("Norme de Norélia", { exact: true })).toBeVisible();

  await nameIt(page, "Numéro de contrat", "Contract number");
  await expect(grid.getByText("contract_number", { exact: true })).toBeVisible();
  await page.getByLabel("Regex", { exact: true }).fill(CONTRACT.pattern);
  await page.getByLabel("Exemple juste", { exact: true }).fill(CONTRACT.example);
  await page.getByLabel("Message", { exact: true }).fill(REFUSED);
  await button(page, "Créer la norme").click();

  // Back to the field, as it was left.
  await shows(page, "Nouveau champ");
  await expect(grid.getByText("La norme « Numéro de contrat » est créée et choisie.")).toBeVisible(SLOW);
  await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Référence contrat");
  await expect(norm).toHaveValue("contract_number");
  await expect(grid.getByText("Exemple : CT-2026-0042", { exact: true })).toBeVisible();
  await button(page, "Créer le champ").click();
  await expect(grid.getByText("Le champ « Référence contrat » est créé.")).toBeVisible(SLOW);
  await expect(norm).toHaveValue("contract_number");
});

test("leaving a new norm gives the field back", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await addProperty(admin, REFERENCE);
  await openGrid(admin, page, fieldPath(id));
  const name = page.getByLabel("Nom", { exact: true });
  await expect(name).toHaveValue("Référence contrat");
  await name.fill("Référence du contrat");
  await page.getByLabel("Norme", { exact: true }).selectOption("＋ Nouvelle norme");
  const grid = gridOf(page);
  await shows(page, "Nouvelle norme");
  await button(page, "Annuler").click();
  await expect(name).toHaveValue("Référence du contrat");
  await expect(page.getByLabel("Norme", { exact: true })).toHaveValue("");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  // What was typed is given back only once.
  await page.reload();
  await expect(name).toHaveValue("Référence du contrat");
  await page.getByRole("link", { name: "Contact", exact: true }).click();
  await expect(page.getByRole("region", { name: "Diagramme de l'objet Contact" })).toBeVisible();
});

test("what is wrong in a norm is told, and a value can be tried", async ({ page, company }) => {
  const admin = await company.admin();
  await openGrid(admin, page, "objets/account/nouvelle-norme");
  const grid = gridOf(page);
  await shows(page, "Nouvelle norme");
  await nameIt(page, "Code agence", "Agency code");
  const pattern = page.getByLabel("Regex", { exact: true });
  const example = page.getByLabel("Exemple juste", { exact: true });
  await pattern.fill("AG-[0-9{3}");
  await example.fill("AG-12");
  await page.getByLabel("Message", { exact: true }).fill("AG, puis 3 chiffres");
  await button(page, "Créer la norme").click();
  await expect(
    grid.getByText("Règle mal écrite : un crochet « [ » n'est pas fermé.", { exact: true }),
  ).toBeVisible();
  await expect(pattern).toHaveAttribute("aria-invalid", "true");

  await pattern.fill("AG-[0-9]{3}");
  const tried = page.getByLabel("Une valeur", { exact: true });
  await tried.fill("AG-12");
  await expect(grid.getByText("✕ Refusée", { exact: true })).toBeVisible();
  // The whole value has to match.
  await tried.fill("AG-1234");
  await expect(grid.getByText("✕ Refusée", { exact: true })).toBeVisible();
  await tried.fill("AG-123");
  await expect(grid.getByText("✓ Acceptée", { exact: true })).toBeVisible();

  await button(page, "Créer la norme").click();
  await expect(grid.getByText("L'exemple ne respecte pas la règle.", { exact: true })).toBeVisible();
  await example.fill("AG-042");
  await button(page, "Créer la norme").click();
  await expect(grid.getByText("La norme « Code agence » est créée.")).toBeVisible(SLOW);
  const own = page.getByRole("navigation", { name: "Normes", exact: true });
  await expect(own.getByRole("link", { name: "Code agence" })).toHaveAttribute("aria-current", "true");
});

test("the records that do not respect a new norm are counted, then listed", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  await admin.api("POST", "/schemas/norms", CONTRACT);
  const { id } = await addProperty(admin, REFERENCE);
  for (const [name, reference] of [
    ["Brasserie", "contrat 12"],
    ["Fournil", "CT-2026-12"],
    ["Scierie", "CT-2026-0042"],
  ]) {
    await admin.account(name!, { extended: { reference } });
  }
  await openGrid(admin, page, fieldPath(id));
  const grid = gridOf(page);
  await page.getByLabel("Norme", { exact: true }).selectOption("Numéro de contrat");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("2 comptes ne respectent pas cette norme.")).toBeVisible();
  await grid.getByRole("link", { name: "Voir ces comptes", exact: true }).click();

  await expect(page.getByText("Valeur non conforme : Référence contrat")).toBeVisible();
  await expect(page.getByRole("link", { name: "Brasserie", exact: true })).toBeVisible();
  await expect(page.getByRole("link", { name: "Fournil", exact: true })).toBeVisible();
  await expect(page.getByRole("link", { name: "Scierie", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Tout voir", exact: true }).click();
  await expect(page.getByRole("link", { name: "Scierie", exact: true })).toBeVisible();
});

test("a value that does not respect its norm is refused", async ({ page, company }) => {
  const admin = await company.admin();
  // A new account only asks for what is required.
  await normed(admin, { required: true });
  await addProperty(admin, {
    key: "siret",
    labels: { fr: "SIRET" },
    type: "text",
    required: true,
    norm: "schemas.siret",
  });
  await admin.open(page, "comptes/nouveau");
  const reference = page.getByLabel("Référence contrat");
  await expect(reference).toBeVisible();
  await expect(page.getByText("Exemple : CT-2026-0042")).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Brasserie du Port");
  await reference.fill("CT-2026-42");
  const siret = page.getByLabel("SIRET");
  await siret.fill("732 829 320 00074");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByText(`${REFUSED} Exemple : CT-2026-0042`, { exact: true })).toBeVisible();
  await expect(reference).toHaveAttribute("aria-invalid", "true");
  await reference.fill("CT-2026-0042");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Port", exact: true })).toBeVisible();
  // Spaces are welcome where people write them, and are not kept.
  await expect(page.getByText("73282932000074", { exact: true })).toBeVisible();
});

test("an old value stays, and each of several values is checked", async ({ page, company }) => {
  const admin = await company.admin();
  const { key } = await admin.api<{ key: string }>("POST", "/schemas/norms", CONTRACT);
  const several = { ...REFERENCE, multiple: true, required: false };
  const field = await addProperty(admin, several);
  const extended = { reference: ["ancien", "CT-2026-0042"] };
  const { id } = await admin.account("Brasserie", { extended });
  const schema = await admin.api("PUT", "/schemas/tables/accounts");
  const { labels, multiple, required } = several;
  const position = 0;
  await admin.api("PUT", `/schemas/${schema.id}/fields/${field.id}`, {
    labels,
    multiple,
    required,
    position,
    norm: key,
  });

  await admin.open(page, `comptes/${id}/modifier`);
  const third = page.getByLabel("Référence contrat 3", { exact: true });
  await expect(page.getByLabel("Référence contrat 1", { exact: true })).toHaveValue("ancien");
  await page.getByRole("button", { name: "Ajouter : Référence contrat", exact: true }).click();
  await third.fill("nouveau");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(third).toHaveAttribute("aria-invalid", "true");
  // Below this one only, and once for the whole record.
  await expect(page.getByText(`${REFUSED} Exemple : CT-2026-0042`)).toHaveCount(2);
  await third.fill("CT-2026-0043");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("button", { name: "Enregistrer la fiche" })).toHaveCount(0);
  await expect(page.getByText("CT-2026-0043").first()).toBeVisible();
});

test("the limits of a number", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await addProperty(admin, { key: "rate", labels: { fr: "Remise" }, type: "number", required: true });
  await openGrid(admin, page, fieldPath(id));
  const grid = gridOf(page);
  const maximum = page.getByLabel("Maximum", { exact: true });
  await page.getByLabel("Minimum", { exact: true }).fill("10");
  await maximum.fill("5");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Le maximum est plus petit que le minimum")).toBeVisible();
  await maximum.fill("50");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();

  await page.goto(`/${company.slug}/comptes/nouveau`);
  const rate = page.getByLabel("Remise");
  await expect(rate).toBeVisible();
  await expect(page.getByText("Entre 10 et 50.")).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Brasserie");
  await rate.fill("60");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(rate).toHaveAttribute("aria-invalid", "true");
});

test("the limits of a date", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await addProperty(admin, { key: "renewal", labels: { fr: "Échéance" }, type: "date", required: true });
  await openGrid(admin, page, fieldPath(id));
  const grid = gridOf(page);
  await page.getByLabel("Pas avant", { exact: true }).selectOption("Le jour de la saisie");
  await page.getByLabel("Pas après", { exact: true }).selectOption("Une date fixe");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const last = page.getByLabel("Dernier jour", { exact: true });
  await expect(last).toHaveAttribute("aria-invalid", "true");
  await last.fill("2090-01-31");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();

  await page.goto(`/${company.slug}/comptes/nouveau`);
  const renewal = page.getByLabel("Échéance");
  await expect(renewal).toBeVisible();
  await expect(page.getByText("Entre aujourd'hui et le 31 janvier 2090.")).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Brasserie");
  await renewal.fill("2020-01-01");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(renewal).toHaveAttribute("aria-invalid", "true");
});

test("a norm tells who uses it, and stays", async ({ page, company }) => {
  const admin = await company.admin();
  await normed(admin);
  await openGrid(admin, page, "objets/account");
  const own = page.getByRole("navigation", { name: "Normes", exact: true });
  await opened(page, "Normes");
  await own.getByRole("link", { name: "Numéro de contrat", exact: true }).click();
  const grid = gridOf(page);
  await shows(page, "Numéro de contrat");
  await expect(grid.getByText("La norme reste tant que ce champ existe, même archivé.")).toBeVisible();
  await expect(button(page, "Supprimer")).toHaveCount(0);
  await button(page, "Comptes, Référence contrat").click();
  await shows(page, "Référence contrat");
});

test("a norm that no field has can be deleted", async ({ page, company }) => {
  const admin = await company.admin();
  const { key } = await admin.api<{ key: string }>("POST", "/schemas/norms", CONTRACT);
  await openGrid(admin, page, `objets/account/normes/${key}`);
  const grid = gridOf(page);
  const own = page.getByRole("navigation", { name: "Normes", exact: true });
  await expect(own.getByRole("link", { name: "Numéro de contrat" })).toBeVisible();
  await expect(grid.getByText("Aucun champ", { exact: true })).toBeVisible();
  await button(page, "Supprimer").click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer la norme" }).click();
  await expect(grid.getByText("La norme « Numéro de contrat » est supprimée.")).toBeVisible(SLOW);
  // Another one can be made.
  await expect(own.getByRole("link")).toHaveCount(1);
  await expect(own.getByRole("link", { name: "Nouvelle norme", exact: true })).toBeVisible();
});

test("a new norm is asked for from the left", async ({ page, company }) => {
  const admin = await company.admin();
  await openGrid(admin, page, "objets/contact");
  const own = page.getByRole("navigation", { name: "Normes", exact: true });
  const add = own.getByRole("link", { name: "Nouvelle norme", exact: true });
  // There even before any norm.
  await add.focus();
  await page.keyboard.press("Enter");
  await shows(page, "Nouvelle norme");
  await expect(page).toHaveURL(/\/objets\/contact\/nouvelle-norme\?retour=/);
  await expect(add).toHaveAttribute("aria-current", "true");
  await button(page, "Annuler").click();
  await shows(page, "Contacts");
  await expect(page).toHaveURL(/\/objets\/contact$/);

  await add.click();
  await shows(page, "Nouvelle norme");
  await nameIt(page, "Code agence", "Agency code");
  await page.getByLabel("Regex", { exact: true }).fill("AG-[0-9]{3}");
  await page.getByLabel("Exemple juste", { exact: true }).fill("AG-042");
  await page.getByLabel("Message", { exact: true }).fill("AG, puis 3 chiffres");
  await button(page, "Créer la norme").click();
  await shows(page, "Code agence");
  const made = own.getByRole("link", { name: "Code agence Aucun champ", exact: true });
  await expect(made).toHaveAttribute("aria-current", "true");
  await expect(add).not.toHaveAttribute("aria-current");
});

test("without the right, or with settings locked, no new norm is asked for", async ({
  page,
  company,
  browser,
}) => {
  const admin = await company.admin();
  await admin.api("POST", "/schemas/norms", CONTRACT);
  const ines = await company.member(admin, "Inès Roux", ["accounts.read"]);
  await openGrid(ines, page, "objets/account");
  const own = page.getByRole("navigation", { name: "Normes", exact: true });
  await opened(page, "Normes");
  await expect(own.getByRole("link")).toHaveText([/^Numéro de contrat/]);

  const other = await browser.newPage();
  await other.route("**/api/auth/access/*", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), settings_locked: true } });
  });
  await openGrid(admin, other, "objets/account");
  const locked = other.getByRole("navigation", { name: "Normes", exact: true });
  await opened(other, "Normes");
  await expect(locked.getByRole("link")).toHaveText([/^Numéro de contrat/]);
  await other.close();
});

test("settings locked: a norm is only read", async ({ page, company }) => {
  const admin = await company.admin();
  const { key } = await normed(admin);
  await page.route("**/api/auth/access/*", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), settings_locked: true } });
  });
  await openGrid(admin, page, `objets/account/normes/${key}`);
  const grid = gridOf(page);
  await expect(
    grid.getByText("Changez la norme dans un environnement de test, puis appliquez-la en production."),
  ).toBeVisible();
  await expect(grid.getByText(CONTRACT.pattern, { exact: true })).toBeVisible();
  await expect(grid.getByRole("textbox")).toHaveCount(0);
  await expect(grid.getByRole("link", { name: "Voir les environnements" })).toBeVisible();
  await button(page, "Comptes, Référence contrat").click();
  await expect(button(page, "Numéro de contrat")).toBeVisible();
  await expect(grid.getByText("Essayer", { exact: true })).toHaveCount(0);
});
