import type { Browser, Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { DATABASE_URL } from "./environment.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: customer accounts and servers are common to everyone.
const ADDRESS = "127.0.0.1:3106";
const CUSTOMERS = `http://${ADDRESS}/administration/comptes-clients`;
let stop: () => void;

test.beforeAll(async () => {
  stop = await startEmpty("customers", ADDRESS, { CRM_SECRET_KEY: "ab".repeat(32) });
});

test.afterAll(() => stop());

/** Claire signs up, and creates a customer account. */
async function signUp(browser: Browser): Promise<Page> {
  const page = await (await browser.newContext({ locale: "fr-FR" })).newPage();
  await page.goto(`http://${ADDRESS}/inscription`);
  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByLabel("E-mail").fill("claire@norelia.test");
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon accès" }).click();
  await page.getByLabel("Nom du compte client").fill("Groupe Norélia");
  await page.getByRole("button", { name: "Créer le compte client" }).click();
  await expect(page.getByRole("heading", { name: "Groupe Norélia" })).toBeVisible();
  return page;
}

test("giving resources to a customer account", async ({ page, browser }) => {
  await page.goto(`http://${ADDRESS}/`);
  await page.getByLabel("Votre nom").fill("Gaëlle Bertin");
  await page.getByLabel("E-mail").fill("gaelle@crm.test");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(page.getByRole("heading", { name: "Bonjour Gaëlle" })).toBeVisible();
  await page.goto(CUSTOMERS);
  await expect(page.getByText(/Aucun compte client pour l'instant/)).toBeVisible();

  // Another server, that holds 100 GB.
  const { port, username, password } = new URL(DATABASE_URL);
  await page.goto(`http://${ADDRESS}/administration/serveurs/nouveau`);
  await page.getByLabel("Nom de la connexion").fill("Serveur Nantes");
  await page.getByLabel("Adresse du serveur").fill("127.0.0.1");
  await page.getByLabel("Port").fill(port || "5432");
  await page.getByLabel("Utilisateur").fill(username);
  await page.getByLabel("Mot de passe", { exact: true }).fill(decodeURIComponent(password));
  await page.getByLabel("Espace disque pour le CRM, en Go").fill("100");
  await page.getByRole("button", { name: "Tester la connexion" }).click();
  await page.getByRole("button", { name: "Ajouter la connexion" }).click();
  await expect(page.getByRole("main").getByRole("listitem")).toHaveCount(2);

  const claire = await signUp(browser);
  await claire.goto(CUSTOMERS);
  await expect(claire.getByText("Cette page est réservée à l'administrateur du CRM.")).toBeVisible();

  await page.getByRole("link", { name: "Comptes clients" }).click();
  // Until then, the list is the one of the servers.
  await expect(page.getByRole("heading", { name: "Comptes clients" })).toBeVisible();
  const norelia = page.getByRole("main").getByRole("listitem");
  await expect(norelia).toContainText("Groupe Norélia");
  await expect(norelia).toContainText("Sans ressources");
  await page.getByRole("link", { name: "Attribuer des ressources" }).click();
  await expect(page.getByText(/Créé par Claire Morvan \(claire@norelia.test\)/)).toBeVisible();
  const give = page.getByRole("button", { name: "Attribuer" });
  await page.getByLabel("Nombre d'entreprises").fill("trois");
  await page.getByLabel("Espace pour toutes, en Go").fill("150");
  // No server is chosen in place of the person.
  await expect(give).toHaveAttribute("aria-disabled", "true");
  await page.getByRole("radio", { name: /Serveur Nantes/ }).check();
  // More than the server holds: a warning, and nothing else.
  await expect(page.getByRole("status")).toContainText(/n'a que 100\sGo à attribuer/);
  await give.click();
  await expect(page.getByText(/^Entre 1 et 1\s000\.$/)).toBeVisible();
  await page.getByLabel("Nombre d'entreprises").fill("3");
  await give.click();
  await expect(page).toHaveURL(CUSTOMERS);
  await expect(norelia).toContainText("0 entreprise sur 3");
  await expect(norelia).toContainText(/0\sko sur 150\sGo/);

  await page.getByRole("link", { name: "Groupe Norélia" }).click();
  await page.getByLabel("Espace pour toutes, en Go").fill("50");
  await expect(page.getByRole("status")).toBeEmpty();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(norelia).toContainText(/sur 50\sGo/);

  // Copies have their own number, space and servers.
  await page.getByRole("link", { name: "Groupe Norélia" }).click();
  await page.getByLabel("Autoriser les copies").check();
  const save = page.getByRole("button", { name: "Enregistrer" });
  await expect(save).toHaveAttribute("aria-disabled", "true");
  await page.getByRole("checkbox", { name: /Serveur Nantes/ }).check();
  await page.getByLabel("Espace pour toutes les copies, en Go").fill("60");
  await expect(page.getByRole("status")).toContainText(/n'a plus que 50\sGo/);
  await page.getByLabel("Espace pour toutes les copies, en Go").fill("10");
  await expect(page.getByRole("status")).toBeEmpty();
  await save.click();
  await expect(page.getByText(/^Entre 1 et 1\s000\.$/)).toBeVisible();
  await page.getByLabel("Nombre de copies").fill("5");
  await save.click();
  await expect(norelia).toContainText("0 copie sur 5");

  // The server is kept for it.
  await page.getByRole("link", { name: "Serveurs de bases" }).click();
  await expect(page.getByText(/60\sGo attribués à des comptes clients/)).toBeVisible();
  await page.getByRole("link", { name: "Serveur Nantes" }).click();
  await expect(page.getByRole("button", { name: "Retirer" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  await expect(page.getByText(/il ne peut pas être retiré/)).toBeVisible();

  // Claire creates a company there, and sets it.
  await claire.goto(`http://${ADDRESS}/`);
  await expect(claire.getByRole("heading", { name: "Mes entreprises" })).toBeVisible();
  await expect(claire.getByText("0 sur 3")).toBeVisible();
  await expect(claire.getByText(/^50\sGo disponibles$/)).toBeVisible();
  await expect(claire.getByText("0 sur 5")).toBeVisible();
  await expect(claire.getByText(/^0\sko sur 10\sGo$/)).toBeVisible();
  await expect(claire.getByRole("link", { name: "Administrer le CRM" })).toHaveCount(0);
  await claire.getByLabel("Nom de l'entreprise").fill("Norélia");
  await claire.getByRole("button", { name: "Créer l'entreprise" }).click();
  // Its database is made meanwhile.
  await expect(claire.getByRole("heading", { name: "Réglages" })).toBeVisible({ timeout: 20_000 });
  await expect(claire).toHaveURL(`http://${ADDRESS}/norelia/reglages`);
  await page.reload();
  await expect(page.getByRole("listitem").filter({ hasText: "Norélia" })).toBeVisible();

  // No more than what she was given.
  await page.goto(CUSTOMERS);
  await page.getByRole("link", { name: "Groupe Norélia" }).click();
  await page.getByLabel("Nombre d'entreprises").fill("1");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(norelia).toContainText("1 entreprise sur 1");
  await claire.getByRole("link", { name: "Norélia, changer d'entreprise" }).click();
  await expect(claire.getByText("1 sur 1")).toBeVisible();
  await expect(claire.getByText(/a atteint sa limite\s: 1 entreprise\./)).toBeVisible();
  await expect(claire.getByRole("button", { name: "Créer une entreprise" })).toHaveCount(0);
  await claire.context().close();
});
