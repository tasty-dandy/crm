import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("a preset starts the new addresses in France", async ({ page, company }) => {
  const claire = await company.admin();
  const { id: account } = await claire.account("Aciéries Durand");

  // Built next to the objects.
  await claire.open(page, "objets");
  await page.getByRole("link", { name: "Presets" }).click();
  await expect(page.getByText("Un preset remplit d'avance")).toBeVisible();
  await page.getByRole("link", { name: "Nouveau preset" }).click();
  await page.getByLabel("Nom du preset").fill("Espagne");
  await page.getByLabel("S'applique à").selectOption("Adresse");
  await page.getByRole("button", { name: "Créer le preset" }).click();
  await expect(page.getByText("Remplissez au moins une valeur.")).toBeVisible();
  await page.getByLabel("Pays").selectOption("Espagne");
  await page.getByRole("button", { name: "Créer le preset" }).click();
  await expect(row(page, "Pays : Espagne")).toContainText("Aucun profil");
  await claire.api("POST", "/presets", {
    target: "accounts.addresses",
    labels: { fr: "Madrid" },
    fields: { country: "ES", city: "Madrid" },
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
  await page.getByRole("link", { name: "Madrid" }).click();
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
    const made = await claire.api("POST", "/presets", { target, labels: { fr: "Groupe" }, fields });
    given.push({ preset_id: made.id, is_default: true });
  }
  await claire.api("PUT", `/presets/profiles/${profiles[0]!.id}`, given);

  await claire.open(page, "comptes/nouveau");
  await expect(page.getByLabel("Site web")).toHaveValue("https://groupe.test");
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
