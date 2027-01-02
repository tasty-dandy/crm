import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own, with a copy.
const ADDRESS = "127.0.0.1:3209";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };
const TERMS = "m_sales.base__accounts__terms";
const ONE = "/schemas/modules/sales/linked_tables";

test.use({ actionTimeout: 15_000 });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("own_rights", ADDRESS, {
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

async function shot(page: Page, name: string) {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test("the conditions of an account are not for everyone", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy, token } = all;
  const inCopy = <T = { id: string }>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const seller = await member(all, "Paul", ["accounts.read", "accounts.write"]);
  const accountant = await member(all, "Anne", ["accounts.read"]);

  await inCopy("POST", "/schemas/modules", {
    key: "sales", labels: { fr: "Ventes" }, descriptions: {}, needs: ["base"],
  });
  await inCopy("POST", ONE, {
    object: "accounts", key: "terms", labels: { fr: "Conditions commerciales" }, kind: "specialization", guard: null,
  });
  const { id: fields } = await inCopy("PUT", `/schemas/tables/${TERMS}`);
  const field = { type: "text", multiple: false };
  await inCopy("POST", `/schemas/${fields}/fields`, { ...field, key: "payment", labels: { fr: "Paiement" }, required: true });
  await inCopy("POST", `/schemas/${fields}/fields`, { ...field, key: "discount", labels: { fr: "Remise" }, required: false });

  // The setting of the specialization.
  const page = await pageOf(browser, token);
  await page.setViewportSize({ width: 1500, height: 950 });
  const recette = `${HOME}/${copy.slug}`;
  const settings = `${recette}/objets/account/tables/${TERMS}`;
  await page.goto(settings);
  const own = page.locator(".pg").getByLabel("Droits séparés de la fiche", { exact: true });
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  await expect(own).toHaveValue("false", SLOW);
  await own.selectOption({ label: "Oui" });
  await shot(page, "droits-reglage");
  await save.click();
  await expect(page.locator(".pg").getByText("Enregistré")).toBeVisible(SLOW);

  // In the roles, its line is under the accounts. The rights are those of the accounts.
  const box = (name: string) =>
    page.getByRole("checkbox", { name: `Comptes, Conditions commerciales : ${name}`, exact: true });
  await page.goto(`${recette}/reglages/roles`);
  await page.getByRole("link", { name: "Rôle de Paul" }).click();
  await expect(box("voir")).toBeChecked();
  await expect(box("créer et modifier")).toBeChecked();
  await box("créer et modifier").uncheck();
  await shot(page, "droits-role");
  await save.click();
  await page.getByRole("link", { name: "Rôle de Anne" }).click();
  await expect(box("voir")).toBeChecked();
  await expect(box("créer et modifier")).not.toBeChecked();
  await box("créer et modifier").check();
  await save.click();
  await expect(page.getByRole("link", { name: "Rôle de Anne" })).toBeVisible();
  await inCopy("POST", "/environments/batch/close", { name: "Conditions" });

  // Paul adds an account: what he cannot fill in is not asked.
  const paul = await pageOf(browser, seller);
  await paul.goto(`${recette}/comptes/nouveau`);
  await paul.getByLabel("Nom", { exact: true }).fill("Garage Lavigne");
  await expect(paul.getByLabel("Paiement")).toHaveCount(0);
  await paul.getByRole("button", { name: "Créer le compte" }).click();
  await expect(paul.getByRole("heading", { name: "Garage Lavigne" })).toBeVisible(SLOW);
  await expect(paul).toHaveURL(/\/comptes\/[0-9a-f-]{36}/);
  const address = paul.url();
  const missing = "Conditions commerciales : « Paiement » est à compléter.";
  await expect(paul.getByText(missing)).toBeVisible();

  // Anne fills it in, and nothing else.
  const anne = await pageOf(browser, accountant);
  await anne.goto(address);
  await expect(anne.getByText(missing)).toBeVisible(SLOW);
  await shot(anne, "droits-a-completer");
  await anne.getByRole("link", { name: "Modifier", exact: true }).first().click();
  await expect(anne.getByLabel("Nom", { exact: true })).toBeDisabled();
  await anne.getByLabel("Paiement").fill("30 jours");
  await shot(anne, "droits-comptable");
  await anne.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(anne.getByText("30 jours").first()).toBeVisible();
  await expect(anne.getByText(missing)).toHaveCount(0);

  // Paul reads it, and still changes the rest.
  await paul.reload();
  await paul.getByRole("link", { name: "Modifier", exact: true }).first().click();
  const form = paul.locator("form").filter({ has: paul.getByLabel("Nom", { exact: true }) });
  await expect(form.getByText("Lecture seule")).toBeVisible();
  await expect(form.getByText("30 jours")).toBeVisible();
  await expect(form.getByLabel("Paiement")).toHaveCount(0);
  await shot(paul, "droits-commercial");
  await paul.getByLabel("Nom", { exact: true }).fill("Garage Lavigne et fils");
  await paul.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(paul.getByRole("heading", { name: "Garage Lavigne et fils" })).toBeVisible();

  // Without the right to see it, nothing tells that it is there.
  await inCopy("POST", "/environments/batch");
  await page.reload();
  await page.getByRole("link", { name: "Rôle de Paul" }).click();
  await box("voir").uncheck();
  await save.click();
  await expect(page.getByRole("link", { name: "Rôle de Paul" })).toBeVisible();
  await inCopy("POST", "/environments/batch/close", { name: "Rôles" });
  await paul.reload();
  await expect(paul.getByRole("heading", { name: "Garage Lavigne et fils" })).toBeVisible(SLOW);
  await expect(paul.getByText("Conditions commerciales")).toHaveCount(0);
  await expect(paul.getByText("30 jours")).toHaveCount(0);

  // It follows the record again: whoever changes it knows who gets it back.
  await inCopy("POST", "/environments/batch");
  await page.goto(settings);
  await expect(own).toHaveValue("true", SLOW);
  await own.selectOption({ label: "Non" });
  await save.click();
  const dialog = page.getByRole("dialog", { name: "Suivre de nouveau les droits de la fiche ?" });
  await expect(dialog).toContainText("Rôle de Paul");
  await shot(page, "droits-suivre");
  await dialog.getByRole("button", { name: "Suivre la fiche" }).click();
  await expect(dialog).toBeHidden();
  await expect(own).toHaveValue("false");
  await inCopy("POST", "/environments/batch/close", { name: "Conditions" });
  await paul.reload();
  await expect(paul.getByText("30 jours").first()).toBeVisible(SLOW);
});
