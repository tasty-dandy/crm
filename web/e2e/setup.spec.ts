import { expect, giveOneself, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

// An empty CRM: the other tests fill theirs.
const ADDRESS = "127.0.0.1:3101";
let stop: () => void;

test.beforeAll(async () => {
  stop = await startEmpty("setup", ADDRESS);
});

test.afterAll(() => stop());

test("installing an empty CRM", async ({ page, browser }) => {
  await page.goto(`http://${ADDRESS}/`);
  await expect(page.getByRole("heading", { name: "Installer le CRM" })).toBeVisible();
  const other = await browser.newPage();
  await other.goto(`http://${ADDRESS}/`);
  for (const [tab, email] of [
    [page, "claire@norelia.test"],
    [other, "paul@norelia.test"],
  ] as const) {
    await expect(tab.getByLabel("Nom de l'entreprise")).toHaveCount(0);
    await tab.getByLabel("Votre nom").fill("Claire Morvan");
    await tab.getByLabel("E-mail").fill(email);
    await tab.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  }
  // A refused answer keeps the others.
  await page.getByLabel("Votre nom").fill(" ");
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(page.getByLabel("Votre nom")).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByLabel("E-mail")).toHaveValue("claire@norelia.test");

  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(page.getByRole("heading", { name: "Bonjour Claire" })).toBeVisible();
  // No company yet: nothing to choose.
  await expect(page.getByText("Où voulez-vous travailler ?")).toHaveCount(0);
  await expect(page).toHaveTitle(/^Bienvenue/);
  // Leaving halfway loses nothing.
  await page.getByRole("button", { name: "Se déconnecter" }).click();
  await page.getByLabel("E-mail").fill("claire@norelia.test");
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
  await giveOneself(page);
  await page.getByLabel("Nom de l'entreprise").fill("Norélia");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page.getByRole("heading", { name: "Réglages de l'entreprise" })).toBeVisible();
  await expect(page).toHaveURL(`http://${ADDRESS}/norelia/reglages`);

  // Then others, within the limit.
  await page.getByRole("link", { name: "Norélia, changer d'entreprise" }).click();
  await page.getByRole("button", { name: "Créer une entreprise" }).click();
  await page.getByLabel("Nom de l'entreprise").fill("Atelier Brun");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page).toHaveURL(`http://${ADDRESS}/atelier-brun/reglages`);

  await other.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(other.getByRole("alert")).toContainText("déjà installé");
  await other.getByRole("button", { name: "Aller à la connexion" }).click();
  await expect(other.getByRole("button", { name: "Se connecter" })).toBeVisible();
  await other.reload();
  await expect(other.getByRole("button", { name: "Se connecter" })).toBeVisible();
  await other.close();
});
