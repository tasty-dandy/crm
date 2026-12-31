import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { account, INSTALLATION, sales } from "./installation.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3134";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_records", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);

test("an account goes through its steps, one click at a time", async ({ browser }) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const { claire, copy } = all;
  await sales(all);
  await claire(copy.id, "POST", "/workflows/sales", INSTALLATION);
  const reader = await member(all, "Inès", ["accounts.read"]);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Installation" });
  const recette = `${HOME}/${copy.slug}`;
  const acme = await claire<{ id: string }>(copy.id, "POST", "/accounts", account("ACME", "prospect"));
  const address = `${recette}/comptes/${acme.id}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const followed = (on: Page) => on.getByRole("region", { name: "Installation", exact: true });
  const card = followed(page);
  const step = (on: Page) => followed(on).locator("[aria-current=step]");

  // A prospect follows nothing. It starts once it is a customer.
  await page.goto(address);
  await expect(page.getByRole("heading", { name: "ACME", exact: true })).toBeVisible(SLOW);
  await expect(card).toHaveCount(0);
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await page.getByLabel("Statut").selectOption("Client");
  await page.getByRole("button", { name: "Enregistrer la fiche", exact: true }).click();
  await expect(step(page)).toHaveText("À préparer", SLOW);
  await expect(card.getByRole("listitem")).toHaveText(["À préparer", "En cours", "Clôturé"]);
  await expect(
    page.getByText("a démarré le workflow « Installation » à l'étape « À préparer »"),
  ).toBeVisible();
  await expect(page.getByText("Évènement : Compte · Modification").first()).toBeVisible();

  // Someone else has the page open. Someone who only reads sees no button.
  const other = await pageOf(browser, all.token);
  await other.goto(address);
  await expect(step(other)).toHaveText("À préparer", SLOW);
  const ines = await pageOf(browser, reader);
  await ines.goto(address);
  await expect(step(ines)).toHaveText("À préparer", SLOW);
  await expect(followed(ines).getByRole("button", { name: "Lancer" })).toHaveCount(0);
  await ines.close();

  // Its field is filled in there. Two clicks, then the other person: it advances once.
  await card.getByLabel(/^Effectif/).fill("20");
  await expect(card.getByText("Enregistrez d'abord ce que vous venez de saisir.")).toBeVisible();
  await card.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(card.getByText("Enregistrez d'abord ce que vous venez de saisir.")).toHaveCount(0);
  await card.getByRole("button", { name: "Lancer", exact: true }).dblclick();
  await expect(step(page)).toHaveText("En cours");
  await followed(other).getByRole("button", { name: "Lancer", exact: true }).click();
  await expect(step(other)).toHaveText("En cours");
  await expect(followed(other)).toContainText("La fiche a changé d'étape entre-temps.");
  await other.close();
  const advanced = page.getByText("a fait avancer « Installation » : À préparer → En cours");
  await expect(advanced).toHaveCount(1);

  // A condition that is not met tells what is missing.
  const finish = card.getByRole("button", { name: "Clôturer", exact: true });
  await expect(finish).toHaveAttribute("aria-disabled", "true");
  await expect(card.getByText("Il faut plus de 100 personnes.")).toBeVisible();
  await card.getByLabel(/^Effectif/).fill("150");
  await card.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(card.getByText("Il faut plus de 100 personnes.")).toHaveCount(0);

  // What a step that is over looked like.
  await card.getByRole("button", { name: "Voir l'étape « À préparer »" }).click();
  const past = page.getByRole("region", { name: "Installation · À préparer" });
  await expect(past).toContainText("Effectif");
  await expect(past).toContainText("20");
  await card.getByRole("button", { name: "Voir l'étape « À préparer »" }).click();

  // Nothing happens until it is confirmed.
  const asked = page.getByRole("dialog", { name: "Êtes-vous sûr ?" });
  await finish.click();
  await asked.getByRole("button", { name: "Annuler" }).click();
  await expect(asked).toHaveCount(0);
  await expect(step(page)).toHaveText("En cours");
  const last = page.getByText("a fait avancer « Installation » : En cours → Clôturé");
  await expect(last).toHaveCount(0);
  await finish.click();
  await asked.getByRole("button", { name: "Clôturer" }).click();
  await expect(step(page)).toHaveText("Clôturé");
  await expect(card.getByText(/^Fini : /)).toBeVisible();
  await expect(finish).toHaveCount(0);
  await expect(last).toBeVisible();
  await expect(page.getByText("Bouton « Clôturer »")).toBeVisible();
  expect(failures).toEqual([]);
});
