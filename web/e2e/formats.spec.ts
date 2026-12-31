import type { Page } from "@playwright/test";
import { expect, type Person, test } from "./company.ts";

const SIREN = "Un SIREN a 9 chiffres. Exemple : 732 829 320.";
const POSTAL_CODE = "Un code postal français a 5 chiffres. Exemple : 13001.";

const country = (page: Page) => page.getByLabel("Pays", { exact: false });
const save = (page: Page) => page.getByRole("button", { name: "Enregistrer la fiche" }).click();

/** What was typed before the CRM knew the formats. */
function formerly(person: Person, sql: string) {
  person.company.sql(
    `BEGIN;
     SELECT set_config('app.operation_id', gen_random_uuid()::text, true),
            set_config('app.actor', 'migration', true);
     ${sql};
     COMMIT;`,
  );
}

test("a new account has the country of the company at first", async ({ page, company }) => {
  const claire = await company.admin();
  const profiles = await claire.api<{ id: string }[]>("GET", "/profiles");
  const preset = await claire.api("POST", "/presets", {
    target: "accounts",
    labels: { fr: "Avec son numéro" },
    fields: { registration_number: { mode: "constant", value: "732 829 32" } },
  });
  await claire.api("PUT", `/presets/profiles/${profiles[0]!.id}`, [
    { preset_id: preset.id, is_default: true },
  ]);
  await claire.open(page, "comptes/nouveau");
  await expect(country(page)).toHaveValue("FR");
  await expect(page.getByText("Celui de Norélia au départ.")).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Brasserie du Port");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  const siren = page.getByLabel("SIREN");
  await expect(siren).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByText(SIREN, { exact: true })).toBeVisible();
  await expect(page.getByRole("alert")).toContainText(`SIREN : ${SIREN}`);
  // The name of the field follows the country, and nothing is checked without one.
  await country(page).selectOption("Belgique");
  await expect(page.getByText("Celui de Norélia au départ.")).toHaveCount(0);
  await expect(page.getByLabel("Numéro d'entreprise")).toHaveValue("732 829 32");
  await country(page).selectOption("Non renseigné");
  await expect(page.getByText("Sans pays, rien n'est vérifié.")).toBeVisible();
  await country(page).selectOption("France");
  await siren.fill("732 829 320");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Port" })).toBeVisible();
  await expect(page.getByText("732829320", { exact: true })).toBeVisible();
  await expect(page.locator(".facts")).toContainText("France");
});

test("a wrong number is refused, and an empty one is fine", async ({ page, company }) => {
  const claire = await company.admin();
  const { id } = await claire.account("Brasserie du Port", { country: "FR" });
  await claire.open(page, `comptes/${id}/modifier`);
  const siren = page.getByLabel("SIREN");
  const vat = page.getByLabel("Numéro de TVA");
  await siren.fill("732 829 32");
  await save(page);
  await expect(siren).toBeFocused();
  await expect(page.getByText(SIREN, { exact: true })).toBeVisible();
  await siren.fill("");
  await vat.fill("BE0400123416");
  await save(page);
  await expect(vat).toHaveAttribute("aria-invalid", "true");
  await vat.fill("FR44 732829320");
  await save(page);
  await expect(page.getByText("FR44732829320", { exact: true })).toBeVisible();
  await expect(page.getByText("SIREN")).toHaveCount(0);
});

test("a Belgian account, then another country", async ({ page, company }) => {
  const claire = await company.admin();
  const { id } = await claire.account("Brouwerij De Kaai", {
    country: "BE",
    registration_number: "0400.123.416",
    vat_number: "BE0400123416",
  });
  await claire.open(page, `comptes/${id}/modifier`);
  const number = page.getByLabel("Numéro d'entreprise");
  await expect(country(page)).toHaveValue("BE");
  await expect(number).toHaveValue("0400123416");
  await number.fill("400.123.416");
  await save(page);
  await expect(
    page.getByText(
      "Un numéro d'entreprise belge a 10 chiffres et commence par 0 ou 1. Exemple : 0400.123.416.",
      { exact: true },
    ),
  ).toBeVisible();
  await number.fill("0400123416");

  // Nobody touched the number: it still has to go with the new country.
  await country(page).selectOption("France");
  await save(page);
  const siren = page.getByLabel("SIREN");
  await expect(siren).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByText(`${SIREN} Corrigez-le ou videz-le.`, { exact: true })).toBeVisible();
  await siren.fill("732 829 320");
  await save(page);
  await expect(page.getByLabel("Numéro de TVA")).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("Numéro de TVA").fill("");
  await save(page);
  await expect(page.locator(".facts")).toContainText("SIREN");
  const history = page.getByRole("listitem").filter({ hasText: "a modifié la fiche" });
  await expect(history).toContainText("Pays : Belgique → France");
  await expect(history).toContainText("SIREN : 0400123416 → 732829320");
});

test("the page of a Belgian account", async ({ page, company }) => {
  const claire = await company.admin();
  const { id } = await claire.account("Brouwerij De Kaai", {
    country: "BE",
    registration_number: "0400.123.416",
    vat_number: "BE0400123416",
  });
  await claire.open(page, `comptes/${id}`);
  const facts = page.locator(".facts");
  await expect(facts).toContainText("Belgique");
  await expect(facts).toContainText("Numéro d'entreprise");
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByLabel("Numéro d'entreprise").fill("400.123.416");
  await save(page);
  await expect(page.getByLabel("Numéro d'entreprise")).toHaveAttribute("aria-invalid", "true");
  const scroll = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(scroll).toBeLessThanOrEqual(390);
});

test("a former wrong value stays while the rest changes", async ({ page, company }) => {
  const claire = await company.admin();
  const { id } = await claire.account("Atelier Brun", { registration_number: "AB 1234" });
  await claire.open(page, `comptes/${id}/modifier`);
  // Made before accounts had a country: nothing is checked.
  await expect(country(page)).toHaveValue("");
  await expect(page.getByText("Sans pays, rien n'est vérifié.")).toBeVisible();
  await expect(page.getByText("Ce n'est pas")).toHaveCount(0);

  formerly(claire, "UPDATE accounts.accounts SET country = 'FR'");
  await page.reload();
  await expect(page.getByLabel("SIREN")).toHaveValue("AB 1234");
  await expect(page.getByText("Ce n'est pas un SIREN.", { exact: true })).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Atelier Brun et fils");
  await save(page);
  await expect(page.getByRole("heading", { name: "Atelier Brun et fils" })).toBeVisible();
  await expect(page.getByText("AB 1234", { exact: true })).toBeVisible();
});

test("a postal code follows the country of its address", async ({ page, company }) => {
  const claire = await company.admin();
  const { id } = await claire.account("Brasserie du Port", { country: "BE" });
  await claire.open(page, `comptes/${id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  const dialog = page.getByRole("dialog");
  const code = dialog.getByLabel("Code postal");
  const add = dialog.getByRole("button", { name: "Enregistrer l'adresse" });
  await dialog.getByLabel("Adresse", { exact: true }).fill("1 quai du Port");
  await dialog.getByLabel("Ville").fill("Marseille");
  await code.fill("1300");
  await add.click();
  await expect(dialog.getByText(POSTAL_CODE, { exact: true }).first()).toBeVisible();
  await expect(code).toHaveAttribute("aria-invalid", "true");
  await dialog.getByLabel("Pays").selectOption("Royaume-Uni");
  await dialog.getByLabel("Ville").fill("Londres");
  await code.fill("ec1a1bb");
  await add.click();
  await expect(page.getByText("EC1A 1BB Londres")).toBeVisible();

  // Nobody knows how this one writes them.
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  await dialog.getByLabel("Adresse", { exact: true }).fill("2 High Street");
  await dialog.getByLabel("Ville").fill("Accra");
  await dialog.getByLabel("Pays").selectOption("Ghana");
  await code.fill("GA-184");
  await add.click();
  await expect(page.getByText("GA-184 Accra")).toBeVisible();

  formerly(
    claire,
    "UPDATE accounts.addresses SET country = 'FR', postal_code = 'Marseille 1er' WHERE country = 'GH'",
  );
  await page.reload();
  await page.getByRole("button", { name: /2 High Street/ }).first().click();
  await expect(dialog.getByText("Ce n'est pas un code postal français.")).toBeVisible();
  await dialog.getByLabel("Ville").fill("Marseille");
  await add.click();
  await expect(page.getByText("Marseille 1er Marseille")).toBeVisible();
});

test("the diagram of « Modules » shows the country, and the number without one", async ({
  page,
  company,
}) => {
  const claire = await company.admin();
  await claire.open(page, "objets/account");
  const table = page.locator(".react-flow__node").filter({ hasText: "Comptes" }).first();
  await expect(table).toContainText("Pays", { timeout: 20_000 });
  await expect(table).toContainText("Numéro d'entreprise");
  await expect(table).not.toContainText("SIREN");
});
