import type { Page } from "@playwright/test";
import type { PresetObject } from "../src/api/types/PresetObject.ts";
import type { TableName } from "../src/i18n/names.ts";
import { addProperty, expect, test } from "./company.ts";
import { opened } from "./families.ts";

const constants = (values: Record<string, string>) =>
  Object.fromEntries(
    Object.entries(values).map(([key, value]) => [key, { mode: "constant", value }]),
  );

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("a preset starts the new addresses in France", async ({ page, company }) => {
  const claire = await company.admin();
  const { id: account } = await claire.account("Aciéries Durand");

  // Built next to the objects.
  await claire.open(page, "objets");
  const presets = await opened(page, "Presets");
  await expect(presets.getByText("Rien pour l'instant")).toBeVisible();
  await presets.getByRole("link", { name: "Nouveau preset" }).click();
  await page.getByLabel("Nom du preset").fill("Espagne");
  await page.getByLabel("S'applique à").selectOption("Adresse");
  await page.getByRole("button", { name: "Créer le preset" }).click();
  // Then its fields, one by one.
  await expect(page.getByText("Aucun champ pour l'instant.")).toBeVisible();
  const others = page.getByLabel("Ajouter un champ");
  await others.selectOption("Ville");
  await others.selectOption("Pays");
  await expect(others.getByRole("option", { name: "Pays" })).toHaveCount(0);
  const country = page.getByRole("group", { name: "Pays" });
  await expect(country.getByLabel("Remplissage").getByRole("option")).toHaveText([
    "Constante",
    "Copie depuis une source",
  ]);
  await country.getByLabel("Valeur").selectOption("Espagne");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  // One without a value is refused, where it is.
  const city = page.getByRole("group", { name: "Ville" });
  await expect(city.getByLabel("Valeur")).toHaveAttribute("aria-invalid", "true");
  await city.getByRole("button", { name: "Retirer" }).click();
  await expect(others.getByRole("option", { name: "Ville" })).toHaveCount(1);
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Pays : Espagne")).toContainText("Aucun profil");
  await claire.api("POST", "/presets", {
    target: "accounts.addresses",
    labels: { fr: "Madrid" },
    fields: constants({ country: "ES", city: "Madrid" }),
  });

  // Given by the profile of Claire, which is otherwise fixed.
  await claire.open(page, "reglages/profils");
  await page.getByRole("link", { name: "Administrateur" }).click();
  await expect(page.getByLabel("Rôle")).toHaveCount(0);
  const addresses = page.getByRole("group", { name: "Adresse" });
  await addresses.getByRole("checkbox", { name: "Espagne" }).check();
  await addresses.getByLabel("Appliqué par défaut").selectOption("Espagne");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("link", { name: "Créer un profil" })).toBeVisible();

  // Alone, it applies without asking anything.
  await claire.open(page, `comptes/${account}`);
  const add = page.getByRole("button", { name: "Ajouter une adresse" });
  await add.click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Pays")).toHaveValue("ES");
  await expect(dialog.getByLabel("Preset")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Annuler" }).click();

  // With a second one, there is something to choose.
  await claire.open(page, "reglages/profils");
  await page.getByRole("link", { name: "Administrateur" }).click();
  await addresses.getByRole("checkbox", { name: "Madrid" }).check();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("link", { name: "Créer un profil" })).toBeVisible();
  await claire.open(page, `comptes/${account}`);
  await add.click();
  const preset = dialog.getByLabel("Preset");
  await expect(preset.getByRole("option")).toHaveText(["Aucun preset", "Espagne", "Madrid"]);
  await expect(preset.getByRole("option", { name: "Espagne" })).toHaveJSProperty("selected", true);
  await dialog.getByLabel("Adresse", { exact: true }).fill("Calle Mayor 1");
  await preset.selectOption("Madrid");
  await expect(dialog.getByLabel("Ville")).toHaveValue("Madrid");
  await expect(dialog.getByLabel("Adresse", { exact: true })).toHaveValue("Calle Mayor 1");
  await preset.selectOption("Aucun preset");
  await expect(dialog.getByLabel("Pays")).toHaveValue("FR");
  await expect(dialog.getByLabel("Ville")).toHaveValue("");
  await preset.selectOption("Madrid");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(row(page, "Calle Mayor 1")).toContainText("Espagne");

  // What exists is changed as it is.
  await page.getByRole("button", { name: "Calle Mayor 1", exact: true }).click();
  await expect(dialog.getByLabel("Ville")).toHaveValue("Madrid");
  await expect(preset).toHaveCount(0);
  await dialog.getByRole("button", { name: "Annuler" }).click();

  await claire.open(page, "objets/presets");
  await page.locator(".guards-center").getByRole("link", { name: "Madrid" }).click();
  await expect(page.getByLabel("S'applique à")).toBeDisabled();
  await page.getByRole("button", { name: "Supprimer", exact: true }).click();
  await expect(dialog).toContainText("Un profil l'utilise");
  await dialog.getByRole("button", { name: "Supprimer le preset" }).click();
  await expect(row(page, "Pays : Espagne")).toHaveCount(1);
});

test("a new account and a new contact show what their presets fill", async ({ page, company }) => {
  const claire = await company.admin();
  const profiles = await claire.api<{ id: string }[]>("GET", "/profiles");
  const presets = [
    ["accounts", { status: "customer", website: "https://groupe.test" }],
    ["contacts", { last_name: "Accueil" }],
    ["contacts.phones", { value: "01 02 03 04 05" }],
  ] as const;
  const given = [];
  for (const [target, fields] of presets) {
    const input = { target, labels: { fr: "Groupe" }, fields: constants(fields) };
    const made = await claire.api("POST", "/presets", input);
    given.push({ preset_id: made.id, is_default: true });
  }
  await claire.api("PUT", `/presets/profiles/${profiles[0]!.id}`, given);

  await claire.open(page, "comptes/nouveau");
  await expect(page.getByLabel("Site web")).toHaveValue("https://groupe.test");
  // Its country is that of the company, whose number is not asked for.
  await expect(page.getByLabel("Pays")).toHaveValue("FR");
  await expect(page.getByLabel("SIREN")).toHaveCount(0);
  await page.getByLabel("Nom", { exact: true }).fill("Filiale");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("heading", { name: "Filiale" })).toBeVisible();
  await expect(page.getByText("groupe.test").first()).toBeVisible();

  await claire.open(page, "contacts/nouveau");
  await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Accueil");
  await expect(page.getByLabel("Téléphone", { exact: true })).toHaveValue("01 02 03 04 05");
  await page.getByRole("button", { name: "Créer le contact" }).click();
  await expect(page.getByRole("heading", { name: "Accueil" })).toBeVisible();
  await expect(page.getByText("01 02 03 04 05")).toBeVisible();
});

test("each phone of a new contact has its own preset", async ({ page, company }) => {
  const claire = await company.admin();
  const profiles = await claire.api<{ id: string }[]>("GET", "/profiles");
  const given = [];
  const numbers = { Siège: "01 02 03 04 05", Usine: "02 40 00 00 00" };
  for (const [name, value] of Object.entries(numbers)) {
    const input = { target: "contacts.phones", labels: { fr: name }, fields: constants({ value }) };
    const made = await claire.api("POST", "/presets", input);
    given.push({ preset_id: made.id, is_default: name === "Siège" });
  }
  await claire.api("PUT", `/presets/profiles/${profiles[0]!.id}`, given);

  await claire.open(page, "contacts/nouveau");
  await page.getByLabel("Nom", { exact: true }).fill("Riou");
  await expect(page.getByLabel("Preset · E-mail")).toHaveCount(0);
  const phone = page.getByLabel("Téléphone", { exact: true });
  const preset = page.getByLabel("Preset · Téléphone", { exact: true });
  await expect(preset.getByRole("option")).toHaveText(["Aucun preset", "Siège", "Usine"]);
  await expect(phone).toHaveValue("01 02 03 04 05");
  await preset.selectOption("Usine");
  await expect(phone).toHaveValue("02 40 00 00 00");
  // The other row is on its own, and what is typed there stays.
  await page.getByRole("button", { name: "Ajouter un téléphone" }).click();
  const second = page.getByLabel("Téléphone 2", { exact: true });
  await expect(second).toHaveValue("01 02 03 04 05");
  await second.fill("06 11 22 33 44");
  await page.getByLabel("Preset · Téléphone 2").selectOption("Usine");
  await expect(second).toHaveValue("06 11 22 33 44");
  await page.getByRole("button", { name: "Créer le contact" }).click();
  await expect(page.getByRole("heading", { name: "Riou" })).toBeVisible();
  await expect(page.getByText("02 40 00 00 00")).toBeVisible();
  await expect(page.getByText("06 11 22 33 44")).toBeVisible();
});

/**
 * How to open the form that creates one of each object, whatever the module it
 * comes from. `page`: its address, or the record that it belongs to. A new object
 * does not compile until it is here.
 */
const FORMS: Record<TableName, { page: string; button?: string }> = {
  accounts: { page: "comptes/nouveau" },
  "accounts.addresses": { page: "account", button: "Ajouter une adresse" },
  contacts: { page: "contacts/nouveau" },
  "contacts.emails": { page: "contact", button: "Ajouter un e-mail" },
  "contacts.phones": { page: "contact", button: "Ajouter un téléphone" },
  "contacts.links": { page: "contact", button: "Ajouter un compte" },
};

test("every object lets people choose among its presets", async ({ page, company }) => {
  const claire = await company.admin();
  const profiles = await claire.api<{ id: string }[]>("GET", "/profiles");
  const account = await claire.account("Aciéries Durand");
  const contact = await claire.api("POST", "/contacts", { contact: { last_name: "Riou" } });
  const pages: Record<string, string> = {
    account: `comptes/${account.id}`,
    contact: `contacts/${contact.id}`,
  };
  const objects = await claire.api<PresetObject[]>("GET", "/presets/objects");
  expect(objects.map(({ target }) => target).toSorted()).toEqual(Object.keys(FORMS).toSorted());
  const given = [];
  for (const { target, fields } of objects) {
    const text = fields.find(({ kind }) => kind === "text")!;
    for (const name of ["Premier", "Second"]) {
      const input = { target, labels: { fr: name }, fields: constants({ [text.key]: name }) };
      const { id } = await claire.api("POST", "/presets", input);
      given.push({ preset_id: id, is_default: name === "Premier" });
    }
  }
  await claire.api("PUT", `/presets/profiles/${profiles[0]!.id}`, given);

  for (const [target, form] of Object.entries(FORMS)) {
    await test.step(target, async () => {
      await claire.open(page, pages[form.page] ?? form.page);
      if (form.button) await page.getByRole("button", { name: form.button }).click();
      const inside = form.button ? page.getByRole("dialog") : page.locator("form");
      const preset = inside.getByLabel("Preset", { exact: true });
      await expect(preset.getByRole("option")).toHaveText(["Aucun preset", "Premier", "Second"]);
      const filled = (value: string) =>
        expect
          .poll(() =>
            inside
              .locator("input")
              .evaluateAll((all) => all.map((input) => (input as HTMLInputElement).value)),
          )
          .toContain(value);
      await filled("Premier");
      await preset.selectOption("Second");
      await filled("Second");
    });
  }
});

test("a preset fills the fields that the company added", async ({ page, company }) => {
  const claire = await company.admin();
  const field = { type: "text", multiple: false, required: false };
  await addProperty(claire, { ...field, key: "region", labels: { fr: "Région" } });
  const input = { target: "accounts", labels: { fr: "Ouest" } };
  const { id } = await claire.api("POST", "/presets", input);
  await claire.open(page, `objets/presets/${id}`);
  const others = page.getByLabel("Ajouter un champ");
  const region = page.getByRole("group", { name: "Région" });
  await others.selectOption("Région");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(region.getByLabel("Valeur")).toHaveAttribute("aria-invalid", "true");
  await region.getByLabel("Valeur").fill("Bretagne");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Région : Bretagne")).toHaveCount(1);
  await page.locator(".guards-center").getByRole("link", { name: "Ouest" }).click();
  await expect(region.getByLabel("Valeur")).toHaveValue("Bretagne");
});

test("a preset copies from the company and from the person signed in", async ({ page, company }) => {
  const claire = await company.admin();
  const { id: account } = await claire.account("Aciéries Durand");
  const profiles = await claire.api<{ id: string }[]>("GET", "/profiles");
  const input = { target: "accounts.addresses", labels: { fr: "Chez nous" } };
  const { id } = await claire.api("POST", "/presets", input);
  const given = [{ preset_id: id, is_default: true }];
  await claire.api("PUT", `/presets/profiles/${profiles[0]!.id}`, given);

  await claire.open(page, `objets/presets/${id}`);
  const others = page.getByLabel("Ajouter un champ");
  await others.selectOption("Type");
  const kind = page.getByRole("group", { name: "Type" });
  await expect(kind.getByLabel("Remplissage").getByRole("option")).toHaveCount(1);
  await kind.getByRole("button", { name: "Retirer" }).click();
  await others.selectOption("Rue");
  await others.selectOption("Ville");
  await others.selectOption("Pays");
  for (const [field, source] of [
    ["Ville", "Entreprise › Nom"],
    ["Rue", "Personne connectée › Nom"],
    ["Pays", "Entreprise › Pays de référence"],
  ] as const) {
    const group = page.getByRole("group", { name: field });
    await group.getByLabel("Remplissage").selectOption("Copie depuis une source");
    await expect(group.getByLabel("Source").getByRole("option", { name: source })).toHaveCount(1);
    await group.getByLabel("Source").selectOption(source);
    await expect(group.getByLabel("Valeur")).toHaveCount(0);
  }
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Pays : Entreprise › Pays de référence")).toHaveCount(1);

  // It follows the settings of the company.
  await page.getByRole("link", { name: "Réglages" }).click();
  await page.getByLabel("Pays de référence", { exact: true }).selectOption("Belgique");
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page.getByText("Réglages enregistrés.")).toBeVisible();
  await claire.open(page, `comptes/${account}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByLabel("Pays")).toHaveValue("BE");
  await expect(dialog.getByLabel("Ville")).toHaveValue("Norélia");
  await expect(dialog.getByRole("textbox", { name: "Adresse" })).toHaveValue("Claire Morvan");
});

test("a new address copies from its account and from the group above", async ({ page, company }) => {
  const claire = await company.admin();
  const { id: group } = await claire.account("Groupe Durand");
  const { id: account } = await claire.account("Aciéries Durand", { parent_id: group });
  const profiles = await claire.api<{ id: string }[]>("GET", "/profiles");
  const input = { target: "accounts.addresses", labels: { fr: "Du compte" } };
  const { id } = await claire.api("POST", "/presets", input);
  const given = [{ preset_id: id, is_default: true }];
  await claire.api("PUT", `/presets/profiles/${profiles[0]!.id}`, given);

  await claire.open(page, `objets/presets/${id}`);
  for (const [field, source] of [
    ["Rue", "Compte › Nom"],
    ["Complément", "Compte › Compte parent › Nom"],
  ] as const) {
    await page.getByLabel("Ajouter un champ").selectOption(field);
    const filled = page.getByRole("group", { name: field });
    await filled.getByLabel("Remplissage").selectOption("Copie depuis une source");
    await filled.getByLabel("Source").selectOption(source);
  }
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Rue : Compte › Nom")).toContainText("Complément : Compte › Compte parent › Nom");

  const dialog = page.getByRole("dialog");
  const opened = async (line1: string, line2: string) => {
    await page.getByRole("button", { name: "Ajouter une adresse" }).click();
    await expect(dialog.getByRole("textbox", { name: "Adresse" })).toHaveValue(line1);
    await expect(dialog.getByLabel("Complément")).toHaveValue(line2);
    await dialog.getByRole("button", { name: "Annuler" }).click();
  };
  await claire.open(page, `comptes/${account}`);
  await opened("Aciéries Durand", "Groupe Durand");
  // Each account has its own, and one without a group leaves the field empty.
  await claire.open(page, `comptes/${group}`);
  await opened("Groupe Durand", "");
});
