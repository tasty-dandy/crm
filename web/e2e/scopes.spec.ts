import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("a role limits the records seen to those of the team", async ({ page, browser, company }) => {
  const claire = await company.admin();
  const paul = await company.member(claire, "Paul Renaud", ["accounts.read", "accounts.write"]);
  const lea = await company.member(claire, "Léa Petit", ["accounts.read"]);
  const team = await claire.api("POST", "/teams", { name: "Nord" });
  type Profile = { id: string; name: string; role_id: string };
  for (const { id, name, role_id } of await claire.api<Profile[]>("GET", "/profiles")) {
    if (!name.startsWith("Profil de")) continue;
    await claire.api("PUT", `/profiles/${id}`, { name, role_id, team_id: team.id });
  }
  const group = await claire.account("Groupe Zénith", { assigned_user_id: claire.id });
  const own = { assigned_user_id: paul.id, parent_id: group.id };
  const acier = await claire.account("Aciéries Paul", own);
  await claire.account("Bois Léa", { assigned_user_id: lea.id });
  await claire.account("Cuir sans personne");

  await claire.open(page, "reglages/roles");
  await page.getByRole("link", { name: "Rôle de Paul Renaud" }).click();
  const seen = page.getByLabel("Comptes : fiches vues");
  await expect(seen).toHaveValue("");
  await expect(seen.getByRole("option")).toHaveText(["Toutes", "Celles de l'équipe", "Les siennes"]);
  // Nothing to limit for what cannot be seen.
  await expect(page.getByLabel("Contacts : fiches vues")).toHaveCount(0);
  await expect(page.getByText("L'équipe vient du profil.")).toHaveCount(0);
  await seen.selectOption("Celles de l'équipe");
  await expect(page.getByText("L'équipe vient du profil.")).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Rôle de Paul Renaud")).toContainText(
    "Comptes : voir, créer et modifier (fiches de l'équipe).",
  );

  const context = await browser.newContext();
  const his = await context.newPage();
  await paul.open(his, "comptes");
  await expect(his.getByText("Aciéries Paul")).toBeVisible();
  await expect(his.getByText("Bois Léa")).toBeVisible();
  await expect(his.getByText("Groupe Zénith")).toHaveCount(0);
  await expect(his.getByText("Cuir sans personne")).toHaveCount(0);
  const people = ["Léa Petit", "Paul Renaud"];
  const filter = his.getByLabel("Responsable");
  await expect(filter.getByRole("option")).toHaveText(["Tous les responsables", ...people]);

  // The group is there, without its name.
  await his.goto(`/${company.slug}/comptes/${acier.id}`);
  await expect(his.getByText("Un groupe que vous ne voyez pas")).toBeVisible();
  // A new one can only be given to those whose records he sees.
  await his.goto(`/${company.slug}/comptes/nouveau`);
  await expect(his.getByLabel("Responsable").getByRole("option")).toHaveText(people);
  await his.getByLabel("Nom", { exact: true }).fill("Dentelles");
  await his.getByRole("button", { name: "Créer le compte" }).click();
  await expect(his.getByRole("heading", { name: "Dentelles" })).toBeVisible();

  // Only his own: nobody to choose any more.
  await row(page, "Rôle de Paul Renaud").getByRole("link").click();
  await seen.selectOption("Les siennes");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Rôle de Paul Renaud")).toContainText("(ses fiches)");
  await his.goto(`/${company.slug}/comptes`);
  await expect(his.getByText("Dentelles")).toBeVisible();
  await expect(his.getByText("Bois Léa")).toHaveCount(0);
  await expect(his.getByLabel("Responsable")).toHaveCount(0);
  await context.close();
});
