import { randomUUID } from "node:crypto";
import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("an administrator looks after the members of the company", async ({
  page,
  company,
  browser,
  baseURL,
}) => {
  const claire = await company.admin();
  const email = `paul-${randomUUID().slice(0, 8)}@norelia.test`;
  await claire.open(page, "reglages");
  await page.getByRole("link", { name: "Membres" }).click();
  await expect(page.getByText("Ceux qui travaillent dans Norélia")).toBeVisible();
  await expect(row(page, "Claire Morvan")).toContainText("Administrateur");
  await expect(row(page, "Claire Morvan")).toContainText("Vous");
  await expect(page.getByRole("button", { name: "Claire Morvan" })).toHaveCount(0);

  const invite = async (address: string) => {
    await page.getByRole("button", { name: "Inviter une personne" }).click();
    await page.getByLabel("E-mail").fill(address);
    await expect(page.getByRole("radio", { name: /^Membre/ })).toBeChecked();
    await page.getByRole("button", { name: "Créer le lien" }).click();
  };
  await invite(claire.email);
  await expect(page.getByText("Cette personne a déjà accès à l'entreprise.")).toBeVisible();
  await page.getByRole("button", { name: "Annuler", exact: true }).click();

  await invite(email);
  await expect(page.getByRole("heading", { name: `Envoyez ce lien à ${email}` })).toBeVisible();
  const lost = await page.getByLabel("Lien d'invitation").inputValue();
  await page.getByRole("button", { name: "Fermer" }).click();
  await expect(row(page, email)).toContainText("Membre · Invitation en attente, valable jusqu'au");
  await invite(email);
  await expect(page.getByText("Une invitation attend déjà cette personne.")).toBeVisible();
  await page.getByRole("button", { name: `Annuler l'invitation de ${email}` }).click();
  await expect(row(page, email)).toHaveCount(0);
  await page.getByRole("button", { name: "Créer le lien" }).click();
  const link = await page.getByLabel("Lien d'invitation").inputValue();
  expect(link).not.toBe(lost);

  // Paul joins with the link, works on the accounts, and sees no setting.
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const paul = await context.newPage();
  await paul.goto(link);
  await expect(paul.getByText("Membre", { exact: false }).first()).toBeVisible();
  const session = await company.join(link, "Paul Renaud", email);
  await session.open(paul, "comptes");
  await expect(paul.getByRole("link", { name: "Nouveau compte" }).first()).toBeVisible();
  await expect(paul.getByRole("link", { name: "Contacts" })).toBeVisible();
  await expect(paul.getByRole("link", { name: "Réglages" })).toHaveCount(0);
  await paul.goto(`/${company.slug}/reglages/membres`);
  await expect(paul.getByText("Ces réglages sont réservés aux administrateurs")).toBeVisible();
  await expect(paul.getByRole("link", { name: "Membres" })).toHaveCount(0);

  const mine = { assigned_user_id: session.id };
  const { id } = await claire.account("Brasserie", mine);
  await claire.account("Scierie", mine);
  const person = { contact: { last_name: "Diallo", ...mine } };
  const contact = await claire.api("POST", "/contacts", person);

  // Another profile applies at once.
  await page.reload();
  await page.getByRole("button", { name: "Paul Renaud" }).click();
  await page.getByRole("radio", { name: /^Administrateur/ }).check();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Paul Renaud")).toContainText(`${email} · Administrateur`);
  await paul.reload();
  await expect(paul.getByRole("link", { name: "Membres" })).toBeVisible();

  await page.getByRole("button", { name: "Paul Renaud" }).click();
  await page.getByRole("button", { name: "Couper l'accès…" }).click();
  const dialog = page.getByRole("dialog", { name: "Couper l'accès de Paul Renaud ?" });
  await expect(dialog.getByRole("row", { name: /^Responsable/ })).toContainText("2 comptes et 1 contact");
  const successor = dialog.getByLabel("Qui reprend : Responsable");
  await expect(successor).toHaveValue(claire.id);
  await expect(successor.getByRole("option")).toHaveText(["Claire Morvan", "Sans responsable"]);
  await dialog.getByRole("button", { name: "Couper l'accès" }).click();
  await expect(dialog).toHaveCount(0);
  const removed = page.getByRole("region", { name: "Accès coupé" });
  await expect(removed).toContainText("Paul Renaud");
  await paul.reload();
  await expect(paul.getByRole("heading", { name: "Accès impossible" })).toBeVisible();

  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.getByRole("heading", { name: "Brasserie" })).toBeVisible();
  await expect(page.getByText("Claire Morvan").first()).toBeVisible();
  await expect(page.getByText("Paul Renaud").first()).toBeVisible();

  await page.goto(`/${company.slug}/contacts/${contact.id}`);
  await expect(page.getByRole("heading", { name: "Diallo", exact: true })).toBeVisible();
  // Once, although other records changed with it.
  await expect(page.getByText("Responsable : Paul Renaud → Claire Morvan")).toHaveCount(1);

  // Back with the same profile, but without the accounts.
  await page.goto(`/${company.slug}/reglages/membres`);
  await page.getByRole("button", { name: "Rendre l'accès à Paul Renaud" }).click();
  await expect(removed).toHaveCount(0);
  await page.getByRole("button", { name: "Paul Renaud" }).click();
  await expect(page.getByRole("radio", { name: /^Administrateur/ })).toBeChecked();
  await page.getByRole("button", { name: "Couper l'accès…" }).click();
  await expect(dialog).toContainText("vous pourrez lui rendre l'accès");
  await expect(dialog.getByRole("combobox")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await paul.reload();
  await expect(paul.getByRole("link", { name: "Membres" })).toBeVisible();
  await context.close();
});
