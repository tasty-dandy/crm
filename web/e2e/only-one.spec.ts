import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { putInProduction } from "./production.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own, with a copy.
const ADDRESS = "127.0.0.1:3208";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

test.use({ actionTimeout: 15_000 });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("only_one", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

async function shot(page: Page, name: string) {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test("one address of each account is for the invoices", async ({ browser }) => {
  test.slow();
  const { claire, copy, production, token } = await norelia();
  const inCopy = <T = { id: string }>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const live = <T = { id: string }>(method: string, path: string, body?: unknown) =>
    claire<T>(production.id, method, path, body);
  type Call = typeof live;
  const address = (line1: string, city: string) => ({
    kind: "billing", line1, city, country: "FR", extended: {}, specializations: {},
  });
  const durandIn = async (call: Call) => {
    const { id } = await call("POST", "/accounts", { name: "Durand", status: "customer" });
    await call("POST", `/accounts/${id}/addresses`, address("1 rue Haute", "Lyon"));
    await call("POST", `/accounts/${id}/addresses`, address("2 quai Bas", "Nantes"));
    return id;
  };
  await durandIn(live);
  await inCopy("POST", "/environments/batch");
  const { id: fields } = await inCopy("PUT", "/schemas/tables/accounts.addresses");
  const delivery = { key: "delivery", labels: { fr: "Livraison" }, type: "boolean", multiple: false, required: false };
  await inCopy("POST", `/schemas/${fields}/fields`, delivery);

  // « Facturation », in the grid of the addresses.
  const page = await pageOf(browser, token);
  await page.setViewportSize({ width: 1500, height: 950 });
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/account/tables/accounts.addresses/nouveau-champ`);
  const grid = page.locator(".pg");
  await expect(grid).toBeVisible(SLOW);
  await nameIt(page, "Facturation", "Billing");
  const only = grid.getByLabel("Un seul par fiche", { exact: true });
  const always = grid.getByLabel("Toujours un", { exact: true });
  await expect(only).toHaveCount(0);
  await grid.getByLabel("Type", { exact: true }).selectOption({ label: "Oui ou non" });
  await expect(always).toHaveCount(0);
  await only.selectOption({ label: "Oui" });
  await always.selectOption({ label: "Oui" });
  await shot(page, "one-field");
  await page.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(page).toHaveURL(/\/champs\//, SLOW);
  await expect(always).toHaveValue("true");
  // The records wait while the settings change.
  const settled = (name: string) => inCopy("POST", "/environments/batch/close", { name });
  await settled("Facturation");
  const durand = await durandIn(inCopy);

  // The first address has it. Another one takes it with a button.
  await page.goto(`${recette}/comptes/${durand}`);
  const lyon = page.getByRole("listitem").filter({ hasText: "1 rue Haute" });
  const nantes = page.getByRole("listitem").filter({ hasText: "2 quai Bas" });
  const badge = { hasText: /^Facturation$/ };
  await expect(lyon.locator(".chip", badge)).toBeVisible(SLOW);
  await expect(nantes.locator(".chip", badge)).toHaveCount(0);
  await shot(page, "one-addresses");
  await page.getByRole("button", { name: "2 quai Bas : utiliser pour Facturation" }).click();
  await expect(nantes.locator(".chip", badge)).toBeVisible();
  await expect(lyon.locator(".chip", badge)).toHaveCount(0);
  await expect(lyon.getByRole("button", { name: /utiliser pour Facturation/ })).toBeVisible();

  // The history tells both.
  await expect(page.getByText("Facturation, Lyon · Facturation : Oui → Non")).toBeVisible();

  // In its form, it cannot be taken away.
  const dialog = page.getByRole("dialog");
  await page.getByRole("button", { name: "2 quai Bas", exact: true }).click();
  await expect(dialog.getByLabel("Facturation").getByRole("option")).toHaveText(["Oui"]);
  await expect(dialog.getByText("Pour l'enlever, cochez une autre ligne.")).toBeVisible();
  await shot(page, "one-form");
  await dialog.getByRole("button", { name: "Annuler" }).click();

  // Whoever removes it says which one replaces it.
  await nantes.getByRole("button", { name: /^Retirer/ }).click();
  const heir = dialog.getByLabel("« Facturation » passe à");
  await dialog.getByRole("button", { name: "Retirer l'adresse" }).click();
  await expect(dialog.getByText("Dites quelle ligne la remplace.")).toBeVisible();
  await heir.selectOption({ label: "1 rue Haute, Lyon" });
  await shot(page, "one-removal");
  await dialog.getByRole("button", { name: "Retirer l'adresse" }).click();
  await expect(dialog).toBeHidden();
  await expect(nantes).toHaveCount(0);
  await expect(lyon.locator(".chip", badge)).toBeVisible();
  // Nothing is asked for the last one.
  await lyon.getByRole("button", { name: /^Retirer/ }).click();
  await expect(dialog).toBeVisible();
  await expect(heir).toHaveCount(0);
  await dialog.getByRole("button", { name: "Annuler" }).click();

  // A field that exists gets the rule: whoever asks it knows how many records change.
  const two = await inCopy("POST", "/accounts", { name: "Martin", status: "customer" });
  for (const [line, city] of [["3 rue A", "Brest"], ["4 rue B", "Rennes"]] as const) {
    const both = { ...address(line, city), extended: { delivery: true } };
    await inCopy("POST", `/accounts/${two.id}/addresses`, both);
  }
  await inCopy("POST", "/environments/batch");
  await page.goto(`${recette}/objets/account/tables/accounts.addresses`);
  await page.getByRole("button", { name: "Livraison Oui ou non", exact: true }).click(SLOW);
  await only.selectOption({ label: "Oui" });
  const known = grid.getByRole("checkbox", { name: /cochées : 1\./ });
  await expect(known).toBeVisible();
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  await save.click();
  await expect(grid.getByText("1 fiche a plusieurs lignes cochées", { exact: false })).toBeVisible();
  await shot(page, "one-known");
  await known.check();
  await save.click();
  await expect(grid.getByText("Enregistré")).toBeVisible(SLOW);
  await settled("Livraison");
  await page.goto(`${recette}/comptes/${two.id}`);
  await expect(page.locator(".chip", { hasText: /^Livraison$/ })).toHaveCount(1, SLOW);

  // The production says it too, with its own count.
  await page.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(page.getByText("1 fiche n'a aucune ligne cochée : la plus ancienne sera cochée.")).toBeVisible(SLOW);
  await shot(page, "one-production");
  await putInProduction(page);
});
