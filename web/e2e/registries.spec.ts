import { expect, PASSWORD, test } from "./company.ts";
import { startRegistry } from "./registry.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the registries are common to all the companies.
const ADDRESS = "127.0.0.1:3103";
const KEY = "the-key-of-the-registry";
let stop: () => void;
let registry: Awaited<ReturnType<typeof startRegistry>>;

test.beforeAll(async () => {
  registry = await startRegistry(KEY);
  stop = await startEmpty("registries", ADDRESS, {
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_REGISTRY_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  registry.stop();
});

test("allowing a registry, then taking it away", async ({ page }) => {
  await page.goto(`http://${ADDRESS}/`);
  await page.getByLabel("Votre nom").fill("Gaëlle Bertin");
  await page.getByLabel("E-mail").fill("gaelle@crm.test");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(page.getByRole("heading", { name: "Bonjour Gaëlle" })).toBeVisible();
  await page.goto(`http://${ADDRESS}/administration`);
  await page.getByRole("link", { name: "Registres" }).click();
  await expect(page.getByRole("heading", { name: "Aucun registre autorisé" })).toBeVisible();

  const address = `${registry.address}/exemple`;
  await page.getByRole("link", { name: "Autoriser un registre" }).click();
  await page.getByLabel("Nom", { exact: true }).fill("Nos services");
  await page.getByLabel("Adresse").fill("http://registre.exemple.fr");
  const tryOut = page.getByRole("button", { name: "Essayer" });
  await tryOut.click();
  await expect(page.getByText("L'adresse doit être en https")).toBeVisible();
  await page.getByLabel("Adresse").fill(address);
  await page.getByText("Avec une clé").click();
  await page.getByLabel("Nom d'accès").fill("robot");
  await page.getByLabel("Clé", { exact: true }).fill("mauvaise");
  await tryOut.click();
  await expect(page.getByText("Le registre refuse la clé.")).toBeVisible();
  await page.getByLabel("Clé", { exact: true }).fill(KEY);
  await expect(page.getByText("Le registre refuse la clé.")).toHaveCount(0);
  await tryOut.click();
  await expect(page.getByRole("status")).toContainText("accepte la clé");
  await page.getByRole("button", { name: "Autoriser un registre" }).click();

  const line = page.getByRole("table", { name: "Registres" }).getByRole("row").last();
  await expect(line).toContainText(address);
  await expect(line).toContainText("Clé enregistrée");
  await expect(line).toContainText("Aucun service");
  await line.getByRole("link", { name: "Nos services" }).click();

  // The key that is there stays, and is not shown.
  await page.getByRole("link", { name: "Modifier" }).click();
  await expect(page.getByLabel("Clé", { exact: true })).toHaveValue("");
  await page.getByLabel("Nom", { exact: true }).fill("Services maison");
  await tryOut.click();
  await expect(page.getByRole("status")).toContainText("accepte la clé");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Services maison" })).toBeVisible();
  const trace = page.getByRole("region", { name: "Ce qui a été fait" }).getByRole("listitem");
  await expect(trace).toHaveCount(2);
  await expect(trace.first()).toContainText("Modifié : nom");
  await expect(trace.first()).toContainText("par Gaëlle Bertin");

  await page.getByRole("button", { name: "Retirer" }).click();
  await page.getByRole("button", { name: "Retirer le registre" }).click();
  await expect(page.getByRole("heading", { name: "Aucun registre autorisé" })).toBeVisible();
  await expect(trace.first()).toContainText("Retiré");
});
