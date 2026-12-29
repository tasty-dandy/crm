import { expect, giveOneself, PASSWORD, test } from "./company.ts";
import { startGit } from "./git.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3111";
const HOME = `http://${ADDRESS}`;
let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("environments", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

test("a git repository keeps the settings of the company", async ({ page }) => {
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

  await page.getByRole("link", { name: "Environnements" }).click();
  await expect(page.getByText("Sans version")).toBeVisible();
  await page.getByRole("link", { name: "Relier un dépôt git" }).click();
  await expect(page.getByRole("heading", { name: "Relier un dépôt git" })).toBeVisible();

  // Each refusal is beside what is wrong, and nothing is lost.
  const url = page.getByLabel("Adresse du dépôt");
  const key = page.getByLabel("Clé d'accès", { exact: true });
  const link = page.getByRole("button", { name: "Vérifier et relier" });
  await url.fill("git@github.com:norelia/reglages.git");
  await key.fill(git.state.writer);
  await link.click();
  await expect(page.getByText("Une adresse qui commence par https:// est attendue")).toBeVisible();
  await expect(key).toHaveValue(git.state.writer);
  await url.fill(git.state.address);
  await key.fill(git.state.reader);
  await link.click();
  await expect(page.getByText("La clé permet de lire, mais pas d'écrire.")).toBeVisible();
  // The first version waits until the service takes it.
  git.state.full = true;
  await key.fill(git.state.writer);
  await link.click();
  await expect(page.getByRole("heading", { name: "Dépôt git" })).toBeVisible();
  await expect(page.getByText("Vérifié : À l'instant.")).toBeVisible();
  await expect(page.getByText("v1 · Premiers réglages")).toBeVisible();
  await expect(page.getByText("En attente d'envoi vers le dépôt git")).toBeVisible();
  git.state.full = false;
  await page.getByRole("button", { name: "Vérifier" }).click();
  await expect(page.getByText("En attente d'envoi")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect([...git.state.refs.keys()].sort()).toEqual(["refs/heads/crm", "refs/tags/v1"]);

  // The key expires.
  git.state.writer = "nouvelle";
  await page.getByRole("button", { name: "Vérifier" }).click();
  await expect(page.getByText("Le dépôt git ne répond plus comme prévu")).toBeVisible();
  await page.getByRole("link", { name: "Modifier" }).click();
  await expect(page.getByRole("heading", { name: "Modifier le dépôt git" })).toBeVisible();
  await expect(key).toHaveValue("");
  await key.fill("nouvelle");
  await page.getByRole("button", { name: "Vérifier et enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Dépôt git" })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});
