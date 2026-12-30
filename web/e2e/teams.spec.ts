import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("a profile puts people in a team", async ({ page, company }) => {
  const claire = await company.admin();
  await company.member(claire, "Paul Renaud", ["accounts.read"]);
  await claire.open(page, "reglages");
  await page.getByRole("link", { name: "Équipes" }).click();
  await expect(page.getByText("Chacun est dans celle de son profil.")).toBeVisible();
  const name = page.getByLabel("Nom", { exact: true });
  const create = async (team: string) => {
    await page.getByRole("link", { name: "Créer une équipe" }).click();
    await name.fill(team);
    await page.getByRole("button", { name: "Créer l'équipe" }).click();
  };
  await create("Nord");
  await expect(row(page, "Nord")).toContainText("Aucun profil n'a cette équipe");
  await create("Nord");
  await expect(page.getByText("Une équipe porte déjà ce nom.")).toBeVisible();
  await name.fill("Sud");
  await page.getByRole("button", { name: "Créer l'équipe" }).click();
  await expect(row(page, "Sud")).toBeVisible();

  // Paul joins it through his profile.
  await page.getByRole("link", { name: "Profils" }).click();
  await page.getByRole("link", { name: "Profil de Paul Renaud" }).click();
  const team = page.getByLabel("Équipe");
  await expect(team.getByRole("option")).toHaveText(["Aucune équipe", "Nord", "Sud"]);
  await expect(team).toHaveValue("");
  await team.selectOption("Nord");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Profil de Paul Renaud")).toContainText("Équipe : Nord · 1 personne");
  await page.getByRole("link", { name: "Membres" }).click();
  await expect(row(page, "Paul Renaud")).toContainText("Profil de Paul Renaud · Équipe : Nord");

  await page.getByRole("link", { name: "Équipes" }).click();
  await expect(row(page, "Nord")).toContainText("Profil de Paul Renaud · 1 personne");
  // The whole line opens it.
  await row(page, "Nord").click({ position: { x: 5, y: 5 } });
  await name.fill("Nord-Est");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await page.getByRole("link", { name: "Nord-Est" }).click();
  await page.getByRole("button", { name: "Supprimer l'équipe…" }).click();
  const dialog = page.getByRole("dialog", { name: "Nord-Est" });
  await expect(dialog.getByText("Le profil qui a cette équipe n'en aura plus.")).toBeVisible();
  await dialog.getByRole("button", { name: "Supprimer l'équipe" }).click();
  await expect(row(page, "Nord-Est")).toHaveCount(0);
  await expect(row(page, "Sud")).toBeVisible();
  await page.getByRole("link", { name: "Profils" }).click();
  await expect(row(page, "Profil de Paul Renaud")).toContainText(
    "Rôle : Rôle de Paul Renaud · 1 personne",
  );
});
