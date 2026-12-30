import { randomUUID } from "node:crypto";
import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("a member gets a profile, and the profile gives the role", async ({
  page,
  company,
  browser,
  baseURL,
}) => {
  const claire = await company.admin();
  const permissions = ["accounts.read"];
  await claire.api("POST", "/roles", { name: "Lecture", permissions });
  await claire.open(page, "reglages");
  await page.getByRole("link", { name: "Profils" }).click();
  await expect(page.getByText("Ce que reçoit chaque personne")).toBeVisible();
  await expect(row(page, "Toujours là")).toHaveCount(2);
  await expect(row(page, "Administrateur")).toContainText("1 personne");

  await page.getByRole("link", { name: "Créer un profil" }).click();
  const name = page.getByLabel("Nom", { exact: true });
  const role = page.getByLabel("Rôle");
  await expect(role.getByRole("option")).toHaveText(["Administrateur", "Membre", "Lecture"]);
  await expect(role.getByRole("option", { name: "Membre" })).toHaveJSProperty("selected", true);
  await role.selectOption("Lecture");
  await name.fill("Membre");
  await page.getByRole("button", { name: "Créer le profil" }).click();
  await expect(page.getByText("Un profil porte déjà ce nom.")).toBeVisible();
  await name.fill("Commercial");
  await page.getByRole("button", { name: "Créer le profil" }).click();
  await expect(row(page, "Commercial")).toContainText("Rôle : Lecture · Personne");

  // Paul is invited with it.
  const email = `paul-${randomUUID().slice(0, 8)}@norelia.test`;
  await page.getByRole("link", { name: "Membres" }).click();
  await page.getByRole("button", { name: "Inviter une personne" }).click();
  await page.getByLabel("E-mail").fill(email);
  await page.getByRole("radio", { name: /^Commercial/ }).check();
  await expect(page.getByText("Donne le rôle « Lecture ».")).toBeVisible();
  await page.getByRole("button", { name: "Créer le lien" }).click();
  const link = await page.getByLabel("Lien d'invitation").inputValue();
  await expect(row(page, email)).toContainText("Commercial · Invitation en attente");
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const paul = await context.newPage();
  await paul.goto(link);
  await expect(paul.getByText("Vous êtes invité avec le profil « Commercial ».")).toBeVisible();
  const session = await company.join(link, "Paul Renaud", email);
  await session.open(paul, "comptes");
  const create = paul.getByRole("link", { name: "Nouveau compte" });
  await expect(paul.getByRole("heading", { name: "Comptes" })).toBeVisible();
  await expect(create).toHaveCount(0);

  // Another role for the profile applies to those who have it.
  await page.getByRole("link", { name: "Profils" }).click();
  await page.getByRole("link", { name: "Commercial" }).click();
  await expect(page.getByText("à la personne qui a ce profil")).toBeVisible();
  await role.selectOption("Membre");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Commercial")).toContainText("Rôle : Membre · 1 personne");
  await paul.reload();
  await expect(create.first()).toBeVisible();

  await page.getByRole("link", { name: "Commercial" }).click();
  await page.getByRole("button", { name: "Supprimer le profil…" }).click();
  const dialog = page.getByRole("dialog", { name: "Commercial" });
  const successor = dialog.getByLabel("La personne qui a ce profil passera à");
  await expect(successor.getByRole("option")).toHaveText(["Membre", "Administrateur"]);
  await dialog.getByRole("button", { name: "Supprimer le profil" }).click();
  await expect(row(page, "Commercial")).toHaveCount(0);
  await expect(row(page, "MembreTravaille")).toContainText("1 personne");
  await page.getByRole("link", { name: "Membres" }).click();
  await expect(row(page, "Paul Renaud")).toContainText(`${email} · Membre`);
  await context.close();
});
