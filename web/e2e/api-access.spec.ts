import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });
const box = (page: Page, name: string) => page.getByRole("checkbox", { name, exact: true });

test("a person makes access profiles out of their own rights", async ({
  page,
  company,
  browser,
  baseURL,
}) => {
  const claire = await company.admin();
  const given = ["accounts.read", "accounts.write", "accounts.archive", "contacts.read"];
  const paul = await company.member(claire, "Paul Renaud", given);
  const name = page.getByLabel("Nom", { exact: true });
  const heading = page.getByRole("heading", { name: "Accès API", exact: true });
  const link = page.getByRole("link", { name: "Accès API" });

  // Nothing of it without the right, even by its address.
  await paul.open(page, "acces-api");
  await expect(heading).toBeVisible();
  await expect(page.getByText("Pour créer des profils d'accès, demandez l'accès")).toBeVisible();
  await expect(link).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Nouveau profil d'accès" })).toHaveCount(0);

  // The administrator gives it with a role.
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const office = await context.newPage();
  await claire.open(office, "reglages/roles");
  await office.getByRole("link", { name: "Rôle de Paul Renaud" }).click();
  await box(office, "Créer une clé d'API").check();
  await expect(box(office, "Connecter un agent")).not.toBeChecked();
  await office.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(office, "Rôle de Paul Renaud")).toContainText("Créer une clé d'API.");

  await page.goto(`/${company.slug}/comptes`);
  await link.click();
  await expect(page.getByRole("heading", { name: "Aucun profil d'accès" })).toBeVisible();
  await page.getByRole("link", { name: "Nouveau profil d'accès" }).click();

  // From all their rights, that go together as in a role.
  const read = box(page, "Comptes : voir");
  const write = box(page, "Comptes : créer et modifier");
  const archive = box(page, "Comptes : archiver");
  for (const one of [read, write, archive]) await expect(one).toBeChecked();
  await expect(box(page, "Contacts : voir")).toBeChecked();
  await expect(box(page, "Contacts : archiver")).toHaveCount(0);
  await expect(page.getByText("vous ne pouvez pas le donner")).toBeVisible();
  await expect(box(page, "Créer une clé d'API")).toHaveCount(0);
  await read.uncheck();
  await expect(write).not.toBeChecked();
  await expect(archive).not.toBeChecked();
  await archive.check();
  await expect(read).toBeChecked();
  await expect(write).not.toBeChecked();

  // Nothing typed is lost without a word.
  await page.getByRole("link", { name: "Comptes", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Continuer la saisie" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  const submit = page.getByRole("button", { name: "Créer le profil d'accès" });
  await name.fill("Archivage");
  await submit.click();
  await expect(row(page, "Archivage")).toContainText("Comptes : voir, archiver. Contacts : voir.");

  await page.getByRole("link", { name: "Nouveau profil d'accès" }).click();
  await name.fill("Archivage");
  await read.uncheck();
  await submit.click();
  await expect(page.getByText("Un de vos profils d'accès porte déjà ce nom.")).toBeVisible();
  await expect(read).not.toBeChecked();
  await name.fill("Lecture seule");
  await box(page, "Contacts : voir").uncheck();
  await submit.click();
  await expect(page.getByText("Cochez au moins un droit")).toBeVisible();
  await read.check();
  await submit.click();
  await expect(row(page, "Lecture seule")).toContainText("Comptes : voir.");

  // A right taken back, and another one given.
  await office.getByRole("link", { name: "Rôle de Paul Renaud" }).click();
  await box(office, "Comptes : archiver").uncheck();
  await box(office, "Contacts : créer et modifier").check();
  await office.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(office, "Rôle de Paul Renaud")).toContainText("Comptes : voir, créer");
  await page.reload();
  await expect(row(page, "Archivage")).toContainText("Comptes : voir. Contacts : voir.");
  await expect(row(page, "Archivage")).toContainText(
    "Vous n'avez plus ce droit : « Comptes : archiver ».",
  );
  await expect(row(page, "Lecture seule")).not.toContainText("Vous n'avez plus");
  // The whole line opens it.
  await row(page, "Archivage").click({ position: { x: 5, y: 5 } });
  await expect(archive).toBeChecked();
  await expect(box(page, "Contacts : créer et modifier")).not.toBeChecked();
  await expect(page.getByText("« Contacts : créer et modifier ». Il n'est pas coché.")).toBeVisible();
  await archive.uncheck();
  await expect(page.getByText("Vous n'avez plus ce droit")).toHaveCount(0);
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Archivage")).not.toContainText("Vous n'avez plus");

  await page.getByRole("link", { name: "Archivage" }).click();
  await expect(archive).toHaveCount(0);
  await page.getByRole("button", { name: "Supprimer le profil d'accès…" }).click();
  const dialog = page.getByRole("dialog", { name: "Archivage" });
  await dialog.getByRole("button", { name: "Supprimer le profil d'accès" }).click();
  await expect(row(page, "Lecture seule")).toBeVisible();
  await expect(row(page, "Archivage")).toHaveCount(0);
  await context.close();
});
