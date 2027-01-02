import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const OLD = "FR7630006000011234567890189";
const NEW = "FR7630004000031234567890143";
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("a change waits until someone else accepts it", async ({ page, browser, company }) => {
  test.slow();
  const admin = await company.admin();
  const { id } = await admin.api("PUT", "/schemas/tables/accounts");
  const iban = { key: "iban", labels: { fr: "IBAN" }, type: "text", multiple: false };
  const field = await admin.api("POST", `/schemas/${id}/fields`, iban);
  const input = { name: "Hôtel des Lilas", status: "customer", extended: { iban: OLD } };
  const account = await admin.api("POST", "/accounts", input);
  const paul = await company.member(admin, "Paul Renard", ["accounts.write"]);

  // In the grid of the field.
  const grid = page.locator(".pg");
  await admin.open(page, `objets/account/tables/accounts.accounts/champs/${field.id}`);
  const needed = grid.getByLabel("À valider par une autre personne");
  await expect(needed).toBeVisible(SLOW);
  await expect(grid.getByLabel(/peut valider$/)).toHaveCount(0);
  await needed.selectOption({ label: "Oui" });
  await expect(grid.getByLabel(/peut valider$/).first()).toBeVisible();
  await grid.getByLabel(/peut valider$/).last().scrollIntoViewIfNeeded();
  await shot(page, "approval-field");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Enregistré")).toBeVisible(SLOW);

  // Who asks sees the old value, and what waits.
  const other = await browser.newPage();
  const change = async (value: string) => {
    await paul.open(other, `comptes/${account.id}/modifier`);
    await other.getByLabel("IBAN").fill(value);
    await other.getByRole("button", { name: "Enregistrer la fiche" }).click();
  };
  await change(NEW);
  const waits = other.getByRole("region", { name: "Changement en attente : IBAN" });
  await expect(waits).toContainText(NEW, SLOW);
  await expect(waits).toContainText("L'ancienne valeur reste utilisée");
  await expect(waits.getByRole("button", { name: /^Accepter/ })).toHaveCount(0);
  await expect(other.getByText(OLD, { exact: true })).toBeVisible();
  await expect(other.getByRole("link", { name: /À valider/ })).toHaveCount(0);
  await shot(other, "approval-author");

  // An administrator finds it in the menu, and refuses it with a reason.
  await admin.open(page, "a-valider");
  await expect(page.getByRole("link", { name: "À valider 1" })).toBeVisible(SLOW);
  const line = page.getByRole("row", { name: /Hôtel des Lilas/ });
  await expect(line).toContainText(NEW);
  await expect(line).toContainText("Paul Renard");
  await shot(page, "approval-page");
  await line.getByRole("button", { name: /^Refuser/ }).click();
  const dialog = page.getByRole("dialog", { name: "Refuser ce changement ?" });
  await dialog.getByRole("button", { name: "Refuser", exact: true }).click();
  await expect(dialog.getByRole("alert").or(dialog.locator(".error"))).toBeVisible();
  await dialog.getByLabel("Motif").fill("Ce compte n'est pas le leur");
  await shot(page, "approval-refuse");
  await dialog.getByRole("button", { name: "Refuser", exact: true }).click();
  await expect(page.getByText("Rien à valider")).toBeVisible(SLOW);

  await paul.open(other, `comptes/${account.id}`);
  await expect(other.getByRole("status").getByText("Ce compte n'est pas le leur")).toBeVisible(SLOW);
  await shot(other, "approval-refused");

  // Asked again, it is accepted from the record.
  await change(NEW);
  await expect(waits).toContainText(NEW, SLOW);
  await admin.open(page, `comptes/${account.id}`);
  const proposal = page.getByRole("region", { name: "Changement en attente : IBAN" });
  await expect(proposal).toContainText("Paul Renard propose", SLOW);
  await shot(page, "approval-record");
  await proposal.getByRole("button", { name: /^Accepter/ }).click();
  await expect(proposal).toHaveCount(0, SLOW);
  await expect(page.getByText(NEW, { exact: true })).toBeVisible();
  await expect(page.getByText("a accepté le changement : IBAN")).toBeVisible(SLOW);
  await shot(page, "approval-history");

  // Withdrawn by who asked.
  await change(OLD);
  await waits.getByRole("button", { name: /^Retirer ma demande/ }).click();
  await expect(waits).toHaveCount(0, SLOW);

  // What waits is settled before nobody has to accept it any more.
  await change(OLD);
  await expect(waits).toBeVisible(SLOW);
  await other.close();
  await admin.open(page, `objets/account/tables/accounts.accounts/champs/${field.id}`);
  await needed.selectOption({ label: "Non" });
  await grid.getByLabel("Changements en attente (1)").selectOption({ label: "Les accepter" });
  await shot(page, "approval-settle");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Enregistré")).toBeVisible(SLOW);
  await admin.open(page, `comptes/${account.id}`);
  await expect(page.getByText(OLD, { exact: true })).toBeVisible(SLOW);
});
