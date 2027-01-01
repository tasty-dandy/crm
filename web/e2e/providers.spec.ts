import { expect, giveOneself, PASSWORD, test } from "./company.ts";
import { startProvider } from "./provider.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: providers need to know its address.
const ADDRESS = "127.0.0.1:3110";
const HOME = `http://${ADDRESS}`;
const SETTINGS = `${HOME}/norelia/reglages/connexion`;
let stop: () => void;
let provider: Awaited<ReturnType<typeof startProvider>>;

test.beforeAll(async () => {
  provider = await startProvider();
  stop = await startEmpty("providers", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  provider.stop();
});

test("signing in with the service of the company", async ({ page, browser }) => {
  test.slow();
  await page.goto(HOME);
  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByLabel("E-mail").fill("claire@norelia.fr");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await giveOneself(page);
  await page.goto(HOME);
  await page.getByLabel("Nom de l'entreprise").fill("Norélia");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page.getByRole("heading", { name: "Réglages" })).toBeVisible({ timeout: 20_000 });

  // Declared with a wrong secret: said beside it, and nobody saw it.
  await page.getByRole("link", { name: "Connexion", exact: true }).click();
  await expect(page.getByText("Toujours là")).toBeVisible();
  await page.getByRole("link", { name: "Ajouter un service" }).click();
  await expect(page.getByLabel("ID de l'annuaire (locataire)")).toBeVisible();
  await page.getByRole("radio", { name: "Un autre" }).check();
  await page.getByLabel("Nom sur le bouton").fill("Norélia ID");
  await expect(page.getByText("1. Chez Norélia ID, inscrivez une application")).toBeVisible();
  const address = await page.getByLabel("Adresse de retour").inputValue();
  expect(address).toMatch(new RegExp(`^${HOME}/connexion/[0-9a-f-]{36}$`));
  await page.getByLabel("Adresse du service").fill(provider.state.issuer);
  await page.getByLabel("Identifiant client").fill("crm");
  await page.getByLabel("Secret client", { exact: true }).fill("un mauvais secret");
  await page.getByLabel("Domaines des e-mails").fill("@norelia.fr");
  await page.getByRole("button", { name: "Enregistrer et tester" }).click();
  await expect(page.getByText("Le test n'a pas abouti")).toBeVisible();
  await expect(page.getByText("Le service de connexion refuse ce secret.")).toBeVisible();
  await expect(page.getByLabel("Adresse de retour")).toHaveValue(address);

  await page.getByLabel("Secret client", { exact: true }).fill("le bon secret");
  await page.getByRole("button", { name: "Enregistrer et tester" }).click();
  await expect(page.getByRole("heading", { name: "La connexion avec Norélia ID marche" })).toBeVisible();
  await expect(page.getByText("Claire Morvan, claire@norelia.fr.")).toBeVisible();
  await expect(page.getByText("Pas proposé")).toBeVisible();

  const visitor = await (await browser.newContext({ locale: "fr-FR" })).newPage();
  await visitor.goto(`${HOME}/norelia`);
  await expect(visitor.getByRole("heading", { name: "Norélia" })).toBeVisible();
  await expect(visitor.getByRole("button", { name: "Continuer avec Norélia ID" })).toHaveCount(0);
  await page.getByRole("button", { name: "Le proposer à tous" }).click();
  await expect(page.getByText("Proposé", { exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { name: /marche$/ })).toHaveCount(0);

  // The address is enough. The service is not known to be Claire's yet.
  await visitor.reload();
  await visitor.getByLabel("E-mail").fill("claire@norelia.fr");
  await visitor.getByLabel("E-mail").press("Tab");
  await expect(
    visitor.getByRole("heading", { name: "Première connexion avec Norélia ID" }),
  ).toBeVisible();
  expect(provider.state.hints.at(-1)).toBe("claire@norelia.fr");
  await expect(visitor.getByLabel("E-mail")).toHaveValue("claire@norelia.fr");
  await visitor.getByLabel("Mot de passe", { exact: true }).fill("un autre mot de passe");
  await visitor.getByRole("button", { name: "Relier et entrer" }).click();
  await expect(visitor.getByRole("alert")).toContainText("E-mail ou mot de passe incorrect.");
  await visitor.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await visitor.getByRole("button", { name: "Relier et entrer" }).click();
  await expect(visitor.getByText("Votre premier client vous attend")).toBeVisible();

  // From the general address too, and without any password from now on.
  await visitor.getByRole("button", { name: "Se déconnecter" }).click();
  await expect(visitor.getByRole("button", { name: "Se connecter" })).toBeVisible();
  await visitor.goto(HOME);
  await visitor.getByLabel("E-mail").fill("claire@norelia.fr");
  await visitor.getByLabel("E-mail").press("Tab");
  await expect(visitor.getByRole("button", { name: "Se déconnecter" })).toBeVisible();

  // Withdrawn: the password is the only way again.
  await page.reload();
  await expect(page.getByText("1 personne l'utilise.")).toBeVisible();
  await page.getByRole("link", { name: "Norélia ID" }).click();
  await page.getByRole("button", { name: "Retirer…" }).click();
  const dialog = page.getByRole("dialog", { name: "Retirer « Norélia ID » ?" });
  await expect(dialog.getByText("1 personne entre avec Norélia ID.")).toBeVisible();
  await expect(dialog.getByText("Personne ne sera bloqué")).toBeVisible();
  await dialog.getByRole("button", { name: "Retirer maintenant" }).click();
  await expect(page).toHaveURL(SETTINGS);
  await expect(page.getByText("Pas proposé")).toBeVisible();
});
