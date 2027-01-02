import { expect, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3104";
let stop: () => void;

test.beforeAll(async () => {
  stop = await startEmpty("sign_up", ADDRESS);
});

test.afterAll(() => stop());

test("signing up, then creating a customer account", async ({ page }) => {
  // Nobody signs up before the administrator.
  await page.goto(`http://${ADDRESS}/inscription`);
  await expect(page.getByRole("heading", { name: "Installer le CRM" })).toBeVisible();
  await page.getByLabel("Votre nom").fill("Gaëlle Bertin");
  await page.getByLabel("E-mail").fill("gaelle@crm.test");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await page.getByRole("link", { name: "Administrer le CRM" }).click();
  const validation = page.getByLabel("Valider les adresses e-mail");
  await expect(validation).toBeDisabled();
  await expect(validation).not.toBeChecked();
  await expect(page.getByText("entre sans que son adresse soit vérifiée")).toBeVisible();
  await page.getByRole("button", { name: "Se déconnecter" }).click();

  await page.goto(`http://${ADDRESS}/`);
  await page.getByRole("link", { name: "S'inscrire" }).click();
  await expect(page.getByRole("heading", { name: "Créer votre accès" })).toBeVisible();
  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByLabel("E-mail").fill("gaelle@crm.test");
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon accès" }).click();
  await expect(page.getByText("Un accès existe déjà avec cet e-mail.")).toBeVisible();
  await expect(page.getByRole("link", { name: "J'ai déjà un accès" })).toBeVisible();
  await page.getByLabel("E-mail").fill("claire@norelia.test");
  await page.getByRole("button", { name: "Créer mon accès" }).click();

  const asked = page.getByRole("heading", { name: "Bonjour Claire, créez votre compte client" });
  await expect(asked).toBeVisible();
  // Leaving halfway: asked again at the next visit.
  await page.getByRole("button", { name: "Se déconnecter" }).click();
  await page.getByLabel("E-mail").fill("claire@norelia.test");
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
  await expect(asked).toBeVisible();

  const elsewhere = await page.context().newPage();
  await elsewhere.goto(`http://${ADDRESS}/`);
  for (const tab of [page, elsewhere]) {
    await tab.getByLabel("Nom du compte client").fill("Groupe Norélia");
  }
  for (const tab of [page, elsewhere]) {
    await tab.getByRole("button", { name: "Créer le compte client" }).click();
    await expect(tab.getByRole("heading", { name: "Groupe Norélia" })).toBeVisible();
    await expect(tab.getByText("En préparation")).toBeVisible();
  }
  await page.goto(`http://${ADDRESS}/administration`);
  await expect(page.getByText("réservée à l'administrateur du CRM")).toBeVisible();
});
