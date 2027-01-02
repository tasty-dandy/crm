import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("a field is worked out with the others, and nobody types it", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  const { id } = await admin.api("PUT", "/schemas/tables/accounts");
  const add = (key: string, fr: string, type: string) =>
    admin.api("POST", `/schemas/${id}/fields`, { key, labels: { fr, en: key }, type, multiple: false });
  await add("quantity", "Quantité", "number");
  await add("price", "Prix unitaire", "number");
  await add("discount", "Remise", "number");
  const account = (name: string, extended: object) =>
    admin.api("POST", "/accounts", { name, status: "customer", extended });
  const chair = await account("Chaise pliante", { quantity: 12, price: 40, discount: 48 });
  await account("Lampe de bureau", { quantity: 2 });

  // « Quantité × Prix unitaire − Remise », made with buttons.
  await page.setViewportSize({ width: 1500, height: 950 });
  await admin.open(page, "objets/account/tables/accounts.accounts/nouveau-champ");
  const grid = page.locator(".pg");
  await expect(grid).toBeVisible(SLOW);
  await nameIt(page, "Total", "Total");
  await grid.getByLabel("Type", { exact: true }).selectOption({ label: "Nombre" });
  await expect(grid.getByLabel("Obligatoire")).toHaveCount(1);
  await grid.getByLabel("Se remplit").selectOption({ label: "Avec les champs de la fiche" });
  await expect(grid.getByLabel("Obligatoire")).toHaveCount(0);
  await grid.getByRole("button", { name: "Composer le calcul" }).click();
  const composer = page.getByRole("dialog", { name: "Le calcul de « Total »" });
  const field = composer.getByLabel("+ Champ");
  const row = (name: string) => composer.getByRole("row", { name: new RegExp(`^${name}`) });
  await field.selectOption({ label: "Quantité" });
  await composer.getByRole("button", { name: "Fois" }).click();
  await field.selectOption({ label: "Nom" });
  // A name is not multiplied.
  await expect(composer.getByText("Seuls des nombres s'additionnent", { exact: false })).toBeVisible();
  await shot(page, "calculated-refused");
  await composer.getByRole("button", { name: "Nom", exact: true }).click();
  await composer.getByRole("button", { name: "Retirer", exact: true }).click();
  await field.selectOption({ label: "Prix unitaire" });
  await composer.getByRole("button", { name: "Moins", exact: true }).click();
  await field.selectOption({ label: "Remise" });
  await expect(row("Chaise pliante")).toContainText("432");
  await expect(row("Lampe de bureau")).toContainText("il manque : Prix unitaire et Remise");
  await shot(page, "calculated-composer");
  await composer.getByRole("button", { name: "Remise", exact: true }).click();
  await composer.getByLabel("Vide vaut zéro").check();
  await expect(row("Lampe de bureau")).not.toContainText("et Remise");
  await composer.getByRole("button", { name: "Utiliser ce calcul" }).click();
  await expect(composer).toHaveCount(0);
  await expect(grid.getByText("Quantité × Prix unitaire − Remise")).toBeVisible();
  await shot(page, "calculated-field");
  await page.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(page).toHaveURL(/\/champs\//, SLOW);
  await expect(grid.getByText("Quantité × Prix unitaire − Remise")).toBeVisible(SLOW);

  // The records that are there are worked out in the background.
  type Values = { extended: Record<string, unknown> };
  const now = async (key: string) => (await admin.api<Values>("GET", `/accounts/${chair.id}`)).extended[key];
  await expect.poll(() => now("total"), SLOW).toBe(432);

  // On the record, it follows what is typed.
  await admin.open(page, `comptes/${chair.id}`);
  const total = page.locator("dl.facts > div", { hasText: "Total" });
  await expect(total.getByText("Calculé")).toBeVisible(SLOW);
  await expect(total).toContainText("432");
  await shot(page, "calculated-record");
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  const quantity = page.getByLabel("Quantité");
  await expect(quantity).toHaveValue("12", SLOW);
  const result = page.getByLabel("Total Calculé");
  await expect(result).toHaveText("432");
  await expect(page.getByText("On ne peut pas l'écrire à la main.")).toBeVisible();
  await quantity.fill("10");
  await expect(result).toHaveText("352");
  await shot(page, "calculated-typing");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(total).toContainText("352", SLOW);

  // With a choice, for a field that people filled in until now.
  const level = await add("level", "Niveau", "text");
  await admin.api("POST", "/accounts", { name: "Table", status: "customer", extended: { quantity: 3, price: 5, level: "Moyen" } });
  await admin.open(page, `objets/account/tables/accounts.accounts/champs/${level.id}`);
  await expect(grid.getByLabel("Se remplit")).toBeVisible(SLOW);
  await grid.getByLabel("Se remplit").selectOption({ label: "Avec les champs de la fiche" });
  await grid.getByRole("button", { name: "Composer le calcul" }).click();
  const level_ = page.getByRole("dialog", { name: "Le calcul de « Niveau »" });
  const more = level_.getByLabel("Plus de fonctions");
  await level_.getByRole("button", { name: "Si… alors… sinon" }).click();
  await level_.getByLabel("+ Champ").selectOption({ label: "Total" });
  await level_.getByLabel("Comparaison").selectOption({ label: "est supérieur ou égal à" });
  await level_.getByRole("button", { name: "Ajouter ici : Comparée à" }).click();
  await level_.getByRole("button", { name: "+ Nombre" }).click();
  await level_.getByLabel("Nombre", { exact: true }).fill("100,5");
  await level_.getByRole("button", { name: "Ajouter ici : alors" }).click();
  await more.selectOption({ label: "Texte" });
  await level_.getByLabel("Texte", { exact: true }).fill("Grand");
  await level_.getByRole("button", { name: "Ajouter ici : sinon" }).click();
  await more.selectOption({ label: "Texte" });
  await level_.getByLabel("Texte", { exact: true }).last().fill("Petit");
  await expect(level_.getByRole("row", { name: /^Chaise pliante/ })).toContainText("Grand");
  await expect(level_.getByText("1 valeur saisie à la main sera remplacée.")).toBeVisible();
  await shot(page, "calculated-choice");
  await level_.getByRole("button", { name: "Utiliser ce calcul" }).click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const sure = page.getByRole("dialog", { name: "Remplacer les valeurs saisies ?" });
  await expect(sure.getByText("1 valeur saisie à la main sera remplacée.")).toBeVisible();
  await shot(page, "calculated-replacing");
  await sure.getByRole("button", { name: "Remplacer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await expect.poll(() => now("level"), SLOW).toBe("Grand");
  await admin.open(page, `comptes/${chair.id}`);
  await expect(page.locator("dl.facts > div", { hasText: "Niveau" })).toContainText("Grand", SLOW);
  await shot(page, "calculated-both");
});
