import { addProperty, expect, test } from "./company.ts";

test("the company opens languages, and everyone chooses theirs", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "reglages");
  const languages = page.getByRole("form", { name: "Langues" });
  await expect(languages.getByLabel("Français (France)")).toBeChecked();
  await expect(languages.getByLabel("Français (France)")).toBeDisabled();
  // Nothing to choose with a single one.
  await expect(page.getByLabel("Langue", { exact: true })).toHaveCount(0);

  await languages.getByLabel("English (United Kingdom)").check();
  await languages.getByRole("button", { name: "Enregistrer" }).click();
  await expect(languages.getByText("Réglages enregistrés.")).toBeVisible();

  // Names are asked in each language, the others being optional.
  await page.getByRole("link", { name: "Objets" }).click();
  const types = page.getByRole("region", { name: "Types d'adresse" });
  await types.getByLabel("Nouveau type (français)", { exact: true }).fill("Siège social");
  await types.getByLabel("Nouveau type (anglais)").fill("Head office");
  await types.getByRole("button", { name: "Ajouter le type" }).click();
  await expect(types.getByRole("button", { name: "Modifier Siège social" })).toBeVisible();
  await page.getByRole("link", { name: "Propriétés" }).click();
  await page.getByLabel("Nom (français)", { exact: true }).fill("Origine");
  await page.getByLabel("Type").selectOption("Choix dans une liste");
  await page.getByLabel("Choix 1 (français)", { exact: true }).fill("Salon");
  await page.getByLabel("Choix 1 (anglais)", { exact: true }).fill("Trade fair");
  await page.getByRole("button", { name: "Ajouter un choix" }).click();
  await page.getByLabel("Choix 2 (français)", { exact: true }).fill("Site web");
  await page.getByLabel("Nom (anglais)").fill("Source");
  await page.getByRole("button", { name: "Ajouter la propriété" }).click();
  await expect(page.getByRole("row", { name: "Origine" })).toBeVisible();
  await page.getByLabel("Nom (français)", { exact: true }).fill("Effectif");
  await page.getByLabel("Type").selectOption("Nombre");
  await page.getByRole("button", { name: "Ajouter la propriété" }).click();
  await expect(page.getByRole("row", { name: "Effectif" })).toBeVisible();

  await page.getByLabel("Langue", { exact: true }).selectOption("English (United Kingdom)");
  await expect(page.getByRole("heading", { name: "Properties", exact: true })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "en-GB");
  await expect(page.getByRole("row", { name: "Source" })).toContainText("Trade fair, Site web");
  // Not translated: in the language of the company.
  await expect(page.getByRole("row", { name: "Effectif" })).toBeVisible();

  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByLabel(/^Effectif/).fill("1,234.5");
  await page.getByLabel(/^Source/).selectOption("Trade fair");
  await page.getByRole("button", { name: "Save the record" }).click();
  await expect(page.getByText("1,234.5", { exact: true })).toBeVisible();
  await expect(page.getByRole("definition").filter({ hasText: "Trade fair" })).toBeVisible();

  // The choice is kept, and the same record is read in French.
  await page.getByLabel("Language").selectOption("Français (France)");
  await expect(page.getByRole("definition").filter({ hasText: "Salon" })).toBeVisible();
  await expect(page.getByText("1 234,5", { exact: true })).toBeVisible();
});

test("closing a language brings its readers back to the reference", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.api("PUT", "/tenant/cultures", { cultures: ["fr-FR", "de-DE"], culture: "fr-FR" });
  await addProperty(admin, { key: "size", labels: { fr: "Effectif", de: "Größe" }, type: "number" });
  const marc = await company.member(admin, "Marc Delage", ["accounts.read", "schemas.write"]);
  await marc.api("PUT", "/auth/culture", { tenant_id: company.id, culture: "de-DE" });
  await marc.open(page, "comptes");
  await expect(page.getByRole("heading", { name: "Firmen" })).toBeVisible();

  await admin.api("PUT", "/tenant/cultures", { cultures: ["fr-FR"], culture: "fr-FR" });
  await page.reload();
  await expect(page.getByRole("heading", { name: "Comptes" })).toBeVisible();
  // The German name is kept, even when the property changes.
  await page.goto(`/${company.slug}/proprietes`);
  await page.getByRole("button", { name: "Modifier Effectif" }).click();
  await page.getByRole("dialog").getByLabel("Nom").fill("Taille");
  await page.getByRole("dialog").getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("row", { name: "Taille" })).toBeVisible();

  await admin.api("PUT", "/tenant/cultures", { cultures: ["fr-FR", "de-DE"], culture: "de-DE" });
  await page.reload();
  await expect(page.getByRole("row", { name: "Größe" })).toBeVisible();

  // Members see the languages, administrators change them.
  await page.goto(`/${company.slug}/reglages`);
  const languages = page.getByRole("form", { name: "Sprachen" });
  await expect(languages.getByLabel("English (United Kingdom)")).toBeDisabled();
  await expect(languages.getByRole("combobox")).toBeDisabled();
});

test("changing the language of the company", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.api("POST", "/accounts/address-types", { labels: { fr: "Entrepôt" } });
  await admin.open(page, "reglages");
  const languages = page.getByRole("form", { name: "Langues" });
  await languages.getByLabel("Italiano (Italia)").check();
  await languages.getByLabel("Langue de référence").selectOption("Italiano (Italia)");
  await languages.getByLabel("Français (France)").uncheck();
  await languages.getByRole("button", { name: "Enregistrer" }).click();
  // The French of the browser is not open any more. Names given only in French stay.
  await expect(page.locator("html")).toHaveAttribute("lang", "it-IT");
  await page.getByRole("link", { name: "Oggetti" }).click();
  await expect(page.getByText("Entrepôt", { exact: true })).toBeVisible();
  // Those of a new company already have a name in every language.
  await expect(page.getByText("Fatturazione", { exact: true })).toBeVisible();
});

test.describe("with a browser in English", () => {
  test.use({ locale: "en-US" });
  test("pages outside a company speak it", async ({ page, company }) => {
    await page.goto("/connexion");
    await expect(page.locator("html")).toHaveAttribute("lang", "en-US");
    await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
    // A company in French only.
    const admin = await company.admin();
    await admin.open(page, "comptes");
    await expect(page.getByRole("heading", { name: "Comptes" })).toBeVisible();
  });
});
