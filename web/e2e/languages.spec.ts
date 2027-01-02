import { addProperty, expect, nameIt, nameList, test, act } from "./company.ts";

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
  await page.getByRole("link", { name: "Modules" }).click();
  await page.getByRole("button", { name: "Types d'adresse, Liste de valeurs" }).click();
  await page.getByRole("button", { name: "Ajouter une valeur" }).click();
  await nameIt(page, "Siège social", "Head office");
  // Asked once, with the first name.
  await expect(page.getByLabel("Anglais", { exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(page.getByText("« Siège social » est ajoutée.")).toBeVisible();
  await page.getByRole("button", { name: "Fermer" }).click();
  await expect(page.getByRole("button", { name: "Siège social" })).toBeVisible();
  await page.getByRole("button", { name: "Comptes, Objet" }).click();
  await act(page, "Ajouter un champ");
  await nameIt(page, "Effectif", "Head count");
  await page.getByLabel("Type", { exact: true }).selectOption("Nombre");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ « Effectif » est créé.")).toBeVisible();
  await page.getByRole("button", { name: "Comptes, Objet" }).click();
  await act(page, "Ajouter un champ");
  await nameIt(page, "Origine", "Source");
  await page.getByLabel("Type", { exact: true }).selectOption("Liste de valeurs");
  await page.getByLabel("Liste", { exact: true }).selectOption("＋ Nouvelle liste");
  await nameList(page, "Origines du contact", "Contact sources");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ et sa liste sont créés.")).toBeVisible();
  await page.getByRole("button", { name: "Ajouter une valeur" }).click();
  await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
  await nameIt(page, "Salon", "Trade fair");
  await page.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(page.getByText("« Salon » est ajoutée.")).toBeVisible();
  await page.getByRole("button", { name: "Fermer" }).click();

  await page.getByLabel("Langue", { exact: true }).selectOption("English (United Kingdom)");
  await expect(page.getByRole("heading", { name: "Modules", exact: true })).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", "en-GB");
  await expect(page.locator(".pg").getByRole("button", { name: "Trade fair" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Source List" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Head count Number" })).toBeVisible();

  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  await page.getByLabel(/^Head count/).fill("1,234.5");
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
  await page.goto(`/${company.slug}/objets`);
  await page.getByRole("button", { name: "Effectif Nombre" }).click();
  await page.getByLabel("Nom", { exact: true }).fill("Taille");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("button", { name: "Taille Nombre" })).toBeVisible();

  await admin.api("PUT", "/tenant/cultures", { cultures: ["fr-FR", "de-DE"], culture: "de-DE" });
  await page.reload();
  await expect(page.getByRole("button", { name: "Größe Zahl" })).toBeVisible();

  // Members see the languages, administrators change them.
  await page.goto(`/${company.slug}/reglages`);
  const languages = page.getByRole("form", { name: "Sprachen" });
  await expect(languages.getByLabel("English (United Kingdom)")).toBeDisabled();
  await expect(languages.getByRole("combobox")).toBeDisabled();
});

test("the reference country is the one suggested for addresses", async ({ page, browser, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, "reglages");
  const country = page.getByLabel("Pays de référence", { exact: true });
  await expect(country).toHaveValue("FR");
  await country.selectOption("Luxembourg");
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page.getByText("Réglages enregistrés.")).toBeVisible();
  await page.reload();
  await expect(country).toHaveValue("LU");
  await admin.open(page, `comptes/${id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  await expect(page.getByRole("dialog").getByLabel("Pays")).toHaveValue("LU");
  await page.getByRole("dialog").getByRole("button", { name: "Annuler" }).click();

  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  const his = await browser.newPage();
  await marc.open(his, "reglages");
  await expect(his.getByLabel("Pays de référence", { exact: true })).toHaveValue("LU");
  await expect(his.getByLabel("Pays de référence", { exact: true })).toBeDisabled();
  await his.close();
  await admin.open(page, "reglages/evenements?evenement=tenant.country_changed");
  await page.getByRole("button", { name: /Changement de pays/ }).click();
  await expect(page.getByRole("row", { name: "Pays" })).toContainText("Luxembourg");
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
  await page.getByRole("link", { name: "Moduli" }).click();
  await page.getByRole("button", { name: "Tipi di indirizzo, Elenco di valori" }).click();
  await expect(page.getByRole("button", { name: "Entrepôt" })).toBeVisible();
  // Those of a new company already have a name in every language.
  await expect(page.getByRole("button", { name: "Fatturazione" })).toBeVisible();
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

test("a company in English is asked for a single name", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.api("PUT", "/tenant/cultures", { cultures: ["en-GB", "fr-FR"], culture: "en-GB" });
  await admin.api("PUT", "/auth/culture", { tenant_id: company.id, culture: "en-GB" });
  await admin.open(page, "objets");
  await act(page, "Add a field");
  await expect(page.getByRole("heading", { name: "New field", exact: true })).toBeVisible();
  await page.getByLabel("Name", { exact: true }).fill("Delivery hours");
  await expect(page.getByText("delivery_hours", { exact: true })).toBeVisible();
  await expect(page.getByLabel("Name in English")).toHaveCount(0);
  await page.getByRole("button", { name: "Create the field" }).click();
  await expect(page.getByRole("heading", { name: "Delivery hours", exact: true })).toBeVisible();
});
