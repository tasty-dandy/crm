import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { DATABASE_URL, PROGRAM } from "./environment.ts";
import { expect, PASSWORD, test } from "./company.ts";

// An empty CRM: the other tests fill theirs.
const ADDRESS = "127.0.0.1:3101";
const database = "crm_e2e_setup";
const url = Object.assign(new URL(DATABASE_URL), { pathname: `/${database}` }).href;
let server: ChildProcess;

test.beforeAll(async () => {
  for (const command of [
    `DROP DATABASE IF EXISTS ${database} WITH (FORCE)`,
    `CREATE DATABASE ${database}`,
  ]) {
    execFileSync("psql", [process.env["DATABASE_URL"]!, "-q", "-c", command]);
  }
  server = spawn(PROGRAM, ["serve", "--listen", ADDRESS], {
    env: { ...process.env, DATABASE_URL: url, RUST_LOG: "info", NO_COLOR: "1" },
    stdio: ["ignore", "ignore", "pipe"],
  });
  await new Promise<void>((started, failed) => {
    let logs = "";
    server.stderr!.on("data", (chunk) => {
      logs += chunk;
      if (logs.includes("server started")) started();
    });
    server.on("exit", () => failed(new Error(logs)));
  });
});

test.afterAll(() => {
  server.kill();
});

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
  await page.getByLabel("Nom de l'entreprise").fill("Norélia");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page.getByText("Votre premier client vous attend")).toBeVisible();
  await expect(page).toHaveURL(`http://${ADDRESS}/norelia/societes`);

  // Someone with the right may create others.
  await page.getByRole("link", { name: "Norélia, changer d'entreprise" }).click();
  await page.getByRole("button", { name: "Créer une entreprise" }).click();
  await page.getByLabel("Nom de l'entreprise").fill("Atelier Brun");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page).toHaveURL(`http://${ADDRESS}/atelier-brun/societes`);

  await other.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(other.getByRole("alert")).toContainText("déjà installé");
  await other.getByRole("button", { name: "Aller à la connexion" }).click();
  await expect(other.getByRole("button", { name: "Se connecter" })).toBeVisible();
  await other.reload();
  await expect(other.getByRole("button", { name: "Se connecter" })).toBeVisible();
  await other.close();
});
