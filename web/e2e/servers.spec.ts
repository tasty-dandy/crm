import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { DATABASE_URL } from "./environment.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the servers are common to all the companies.
const ADDRESS = "127.0.0.1:3105";
const SERVERS = `http://${ADDRESS}/administration/serveurs`;
let stop: () => void;

test.beforeAll(async () => {
  stop = await startEmpty("servers", ADDRESS, { CRM_SECRET_KEY: "ab".repeat(32) });
});

test.afterAll(() => stop());

const status = (page: Page) => page.getByRole("status");

test("connecting a server of databases", async ({ page }) => {
  await page.goto(`http://${ADDRESS}/`);
  await page.getByLabel("Votre nom").fill("Gaëlle Bertin");
  await page.getByLabel("E-mail").fill("gaelle@crm.test");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(page.getByRole("heading", { name: "Bonjour Gaëlle" })).toBeVisible();
  await page.goto(`http://${ADDRESS}/administration`);
  await page.getByRole("link", { name: "Serveurs de bases" }).click();
  const servers = page.getByRole("main").getByRole("listitem");
  await expect(servers).toHaveCount(1);
  await expect(servers.first()).toContainText("Espace à régler");

  // The server of the CRM only needs its room.
  // Anywhere on its line opens it.
  const box = (await servers.first().boundingBox())!;
  await servers.first().click({ position: { x: box.width / 3, y: box.height - 6 } });
  await expect(page.getByRole("heading", { name: "CRM", exact: true })).toBeVisible();
  await page.getByRole("link", { name: "Modifier" }).click();
  await expect(page.getByLabel("Adresse du serveur")).toHaveCount(0);
  await page.getByLabel("Espace disque pour le CRM, en Go").fill("beaucoup");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText(/^Entre 1 et 1\s000\s000\.$/)).toBeVisible();
  await page.getByLabel("Espace disque pour le CRM, en Go").fill("500");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText(/utilisés sur 500\sGo/)).toBeVisible();
  await expect(page.getByRole("listitem")).toContainText("Base commune du CRM");
  await expect(page.getByRole("button", { name: "Retirer" })).toHaveCount(0);

  const { port, username, password } = new URL(DATABASE_URL);
  await page.getByRole("main").getByRole("link", { name: "Serveurs de bases" }).click();
  await page.getByRole("link", { name: "Ajouter une connexion" }).click();
  await page.getByLabel("Nom de la connexion").fill("Serveur Nantes");
  await page.getByLabel("Adresse du serveur").fill("127.0.0.1");
  await page.getByLabel("Port").fill(port || "5432");
  await page.getByLabel("Utilisateur").fill(username);
  await page.getByLabel("Mot de passe", { exact: true }).fill("mauvais");
  await page.getByLabel("Espace disque pour le CRM, en Go").fill("250");
  const add = page.getByRole("button", { name: "Ajouter la connexion" });
  const tryOut = page.getByRole("button", { name: "Tester la connexion" });
  await expect(add).toHaveAttribute("aria-disabled", "true");
  await tryOut.click();
  await expect(page.getByRole("alert")).toContainText("Le serveur refuse l'entrée.");
  await expect(add).toHaveAttribute("aria-disabled", "true");
  await page.getByLabel("Mot de passe", { exact: true }).fill(decodeURIComponent(password));
  await expect(page.getByRole("alert")).toHaveCount(0);
  await tryOut.click();
  await expect(status(page)).toContainText("La connexion fonctionne");
  await expect(status(page)).toContainText("Autorisée à créer des bases");
  // What was tested is no longer what is typed.
  await page.getByLabel("Adresse du serveur").fill("https://127.0.0.1");
  await expect(status(page)).toHaveCount(0);
  await expect(add).toHaveAttribute("aria-disabled", "true");
  await tryOut.click();
  await expect(page.getByText(/Une adresse seule est attendue/)).toBeVisible();
  await page.getByLabel("Adresse du serveur").fill("127.0.0.1");
  await tryOut.click();
  await add.click();
  await expect(servers).toHaveCount(2);
  await expect(servers.last()).toContainText(/250\sGo libres sur 250\sGo/);
  await expect(servers.last()).toContainText("Joignable");

  // Its password is not shown again, nor needed for another name.
  await page.getByRole("link", { name: "Serveur Nantes" }).click();
  await expect(page.getByRole("heading", { name: "Aucune base" })).toBeVisible();
  await page.getByRole("link", { name: "Modifier" }).click();
  await expect(page.getByLabel("Mot de passe", { exact: true })).toHaveValue("");
  await page.getByLabel("Nom de la connexion").fill("Serveur Loire");
  await tryOut.click();
  await expect(status(page)).toContainText("La connexion fonctionne");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Serveur Loire" })).toBeVisible();

  await page.getByRole("button", { name: "Retirer" }).click();
  await page.getByRole("button", { name: "Retirer la connexion" }).click();
  await expect(page).toHaveURL(SERVERS);
  await expect(servers).toHaveCount(1);

  // Someone who does not administer the CRM.
  await page.getByRole("button", { name: "Se déconnecter" }).click();
  await expect(page.getByRole("button", { name: "Se connecter" })).toBeVisible();
  await page.goto(`http://${ADDRESS}/inscription`);
  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByLabel("E-mail").fill("claire@norelia.test");
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon accès" }).click();
  await expect(page).not.toHaveURL(/inscription/);
  await page.goto(SERVERS);
  await expect(page.getByText("Cette page est réservée à l'administrateur du CRM.")).toBeVisible();
});
