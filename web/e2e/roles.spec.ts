import { randomUUID } from "node:crypto";
import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });

test("an administrator chooses what each role allows", async ({
  page,
  company,
  browser,
  baseURL,
}) => {
  const claire = await company.admin();
  await claire.open(page, "reglages");
  await page.getByRole("link", { name: "Rôles" }).click();
  await expect(page.getByText("Ce que chacun peut faire dans Norélia")).toBeVisible();
  await expect(row(page, "Administrateur")).toContainText("1 personne");
  await expect(row(page, "Toujours là")).toHaveCount(2);
  await expect(row(page, "Toujours là").getByRole("link")).toHaveCount(0);

  // From what a member may do, the permissions that go together stay together.
  await page.getByRole("link", { name: "Créer un rôle" }).click();
  await expect(page.getByRole("heading", { name: "Créer un rôle" })).toBeVisible();
  const box = (name: string) => page.getByRole("checkbox", { name, exact: true });
  const read = box("Contacts : voir");
  const write = box("Contacts : créer et modifier");
  const archive = box("Contacts : archiver");
  await expect(archive).toBeChecked();
  await read.uncheck();
  await expect(write).not.toBeChecked();
  await expect(archive).not.toBeChecked();
  await write.check();
  await expect(read).toBeChecked();
  await expect(archive).not.toBeChecked();

  await page.getByRole("link", { name: "Membres" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Continuer la saisie" }).click();
  // What is typed behind an open dialog is lost.
  await expect(page.getByRole("dialog")).toHaveCount(0);
  const submit = page.getByRole("button", { name: "Créer le rôle" });
  const name = page.getByLabel("Nom", { exact: true });
  await name.fill("Membre");
  await submit.click();
  await expect(name).toHaveAttribute("aria-invalid", "true");
  await expect(write).toBeChecked();
  await name.fill("Commercial");
  await submit.click();
  await expect(row(page, "Commercial")).toContainText(
    "Comptes : voir, créer et modifier, archiver. Contacts : voir, créer et modifier.",
  );
  await expect(row(page, "Commercial")).toContainText("Personne");

  // Paul has the role through his profile, and loses a permission at once.
  type Role = { id: string; name: string };
  const roles = await claire.api<Role[]>("GET", "/roles");
  const role = roles.find((one) => one.name === "Commercial")!;
  const email = `paul-${randomUUID().slice(0, 8)}@norelia.test`;
  const seller = { name: "Vendeur", role_id: role.id };
  const { id: profile_id } = await claire.api<{ id: string }>("POST", "/profiles", seller);
  const input = { email, profile_id };
  const { token } = await claire.api<{ token: string }>("POST", "/users/invitations", input);
  const session = await company.join(`#${token}`, "Paul Renaud", email);
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const paul = await context.newPage();
  await session.open(paul, "contacts");
  await expect(paul.getByRole("link", { name: "Contacts", exact: true })).toBeVisible();

  await page.reload();
  await expect(row(page, "Commercial")).toContainText("1 personne");
  await page.getByRole("link", { name: "Commercial" }).click();
  await expect(page.getByText("à la personne qui a ce rôle")).toBeVisible();
  await read.uncheck();
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Commercial")).toContainText("Comptes : voir, créer et modifier, archiver.");
  await expect(row(page, "Commercial")).not.toContainText("Contacts");
  await paul.goto(`/${company.slug}/comptes`);
  await expect(paul.getByRole("link", { name: "Nouveau compte" }).first()).toBeVisible();
  await expect(paul.getByRole("link", { name: "Contacts", exact: true })).toHaveCount(0);
  await paul.goto(`/${company.slug}/reglages/roles`);
  await expect(paul.getByText("Ces réglages sont réservés aux administrateurs")).toBeVisible();

  // Without the role, his profile gets that of the members.
  await page.getByRole("link", { name: "Commercial" }).click();
  await page.getByRole("button", { name: "Supprimer le rôle…" }).click();
  const dialog = page.getByRole("dialog", { name: "Commercial" });
  const successor = dialog.getByLabel("Le profil qui a ce rôle passera à");
  await expect(successor.getByRole("option")).toHaveText(["Membre", "Administrateur"]);
  await dialog.getByRole("button", { name: "Supprimer le rôle" }).click();
  await expect(row(page, "Commercial")).toHaveCount(0);
  await expect(row(page, "MembreTravaille")).toContainText("1 personne");
  await paul.goto(`/${company.slug}/contacts`);
  await expect(paul.getByRole("link", { name: "Contacts", exact: true })).toBeVisible();
  await context.close();

  // No profile has this one: no question.
  await claire.api("POST", "/roles", { name: "Lecture", permissions: ["accounts.read"] });
  await page.reload();
  await expect(row(page, "Lecture")).toContainText("Comptes : voir.");
  await page.getByRole("link", { name: "Lecture" }).click();
  await page.getByRole("button", { name: "Supprimer le rôle…" }).click();
  const unused = page.getByRole("dialog", { name: "Lecture" });
  await expect(unused).toContainText("Aucun profil n'a ce rôle.");
  await expect(unused.getByRole("combobox")).toHaveCount(0);
  await unused.getByRole("button", { name: "Supprimer le rôle" }).click();
  await expect(row(page, "Lecture")).toHaveCount(0);
});

test("the right to make modules tells all that it gives", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "reglages/roles/nouveau");
  const right = page.getByRole("checkbox", { name: "Créer des modules", exact: true });
  await expect(right).not.toBeChecked();
  await expect(right).toHaveAccessibleDescription(
    /ouvrir et fermer un lot dans un environnement de test/,
  );
  await page.getByLabel("Nom", { exact: true }).fill("Référent métier");
  await right.check();
  const fields = page.getByRole("checkbox", {
    name: "Personnaliser les propriétés des fiches",
    exact: true,
  });
  await expect(fields).toBeChecked();
  await fields.uncheck();
  await expect(right).not.toBeChecked();
});
