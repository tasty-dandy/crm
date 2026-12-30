import type { Locator, Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";

const add = (page: Page | Locator, name: string) =>
  page.getByRole("button", { name, exact: true }).click();

test("an administrator names conditions, and sees who meets them", async ({ page, company }) => {
  const claire = await company.admin();
  const commerce = await claire.industry("Commerce");
  const food = await claire.industry("Restauration", commerce.id);
  const quai = await claire.account("Brasserie du Quai", { status: "customer", industry: food.key });
  await claire.account("Garage des Dunes", { status: "customer" });
  await claire.account("Atelier Morel");
  const contact = { contact: { last_name: "Riou" }, account: { account_id: quai.id } };
  await claire.api("POST", "/contacts", contact);

  await claire.open(page, "guards");
  await expect(page.getByText("Aucun guard pour le moment")).toBeVisible();
  await page.getByRole("link", { name: "Nouveau guard" }).click();
  await nameIt(page, "Client restaurateur");
  await expect(page.getByText("Complétez les conditions")).toBeVisible();
  const information = page.getByLabel("Information", { exact: true });
  const comparison = page.getByLabel("Comparaison");
  const value = page.getByLabel("Valeur", { exact: true });
  await information.selectOption("Statut");
  await value.selectOption("Client");
  await expect(page.getByText("2 sur 3 (comptes)")).toBeVisible();
  await add(page, "Condition sur la fiche");
  await information.nth(1).selectOption("Secteur");
  await comparison.nth(1).selectOption("est dans");
  await value.nth(1).selectOption("Commerce");
  await expect(page.getByText("1 sur 3 (comptes)")).toBeVisible();

  // On what the account is related to, tried on one of them.
  await add(page, "Condition sur un objet relié");
  const related = page.getByRole("group", { name: "Objet relié" });
  await related.getByLabel("Relation").selectOption("Contacts");
  await add(related, "Condition sur : contact");
  await related.getByLabel("Information", { exact: true }).selectOption("E-mails");
  await related.getByLabel("Comparaison").selectOption("est rempli");
  await expect(page.getByText("0 sur 3 (comptes)")).toBeVisible();
  await page.getByRole("button", { name: "Brasserie du Quai" }).click();
  await expect(page.getByText("Pas rempli", { exact: true })).toBeVisible();
  await expect(page.getByText("1 fiche reliée, dont 0 qui remplit")).toBeVisible();

  // The conditions inside are about contacts: another relation clears them.
  await related.getByLabel("Relation").selectOption("Groupe");
  await page.getByRole("dialog").getByRole("button", { name: "Changer" }).click();
  await expect(related.getByLabel("Comparaison")).toHaveCount(0);
  await related.getByLabel("Relation").selectOption("Contacts");
  await expect(page.getByText("Rempli", { exact: true })).toBeVisible();

  await add(page, "Créer le guard");
  await expect(page.getByRole("heading", { name: "Client restaurateur", level: 1 })).toBeVisible();
  await expect(page.getByText("Aucun usage")).toBeVisible();
  await page.getByRole("link", { name: "Les voir" }).click();
  await expect(page.getByText("Remplissent Client restaurateur")).toBeVisible();
  await expect(page.locator("tbody tr")).toHaveCount(1);
  await add(page, "Tout voir");
  await expect(page.locator("tbody tr")).toHaveCount(3);

  // An industry that it names stays.
  const refused = await page.request.delete(`/api/accounts/industries/${commerce.id}`, {
    headers: { authorization: `Bearer ${claire.token}`, "x-tenant": company.id },
  });
  expect(refused.status()).toBe(409);

  await page.getByRole("link", { name: "Guards" }).click();
  await expect(page.getByRole("listitem").filter({ hasText: "Client restaurateur" })).toContainText(
    "Statut est Client et Secteur est dans Commerce et a au moins un : Contacts",
  );
  await page.getByRole("link", { name: "Client restaurateur" }).click();
  await add(page, "Supprimer");
  await add(page.getByRole("dialog"), "Supprimer le guard");
  await expect(page.getByText("Aucun guard pour le moment")).toBeVisible();
});

test("what is wrong is told where it is", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.open(page, "guards/nouveau");
  await nameIt(page, "Essai");
  await add(page, "Groupe");
  await add(page, "Créer le guard");
  await expect(page.getByText("Valeur à remplir ou à corriger.")).toHaveCount(1);
  await page.getByLabel("Valeur", { exact: true }).first().fill("a");
  await add(page, "Créer le guard");
  const group = page.getByRole("group", { name: "Groupe de conditions" }).nth(1);
  await expect(group.getByText("Valeur à remplir ou à corriger.")).toBeVisible();
  await page.getByRole("link", { name: "Comptes" }).click();
  await add(page.getByRole("dialog"), "Continuer la saisie");
  await expect(group).toBeVisible();
});

test("a guard made on the way leads back", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.open(page, "guards/nouveau?pour=contact&retour=comptes&depuis=Restaurateur");
  await expect(page.getByText("vous reviendrez à « Restaurateur »")).toBeVisible();
  await expect(page.getByLabel("Porte sur")).toBeDisabled();
  await expect(page.getByLabel("Porte sur")).toHaveValue("contact");
  await nameIt(page, "Sans e-mail");
  await page.getByLabel("Information", { exact: true }).selectOption("E-mails");
  await page.reload();
  await expect(page.getByText("vous reviendrez à « Restaurateur »")).toBeVisible();
  await nameIt(page, "Sans e-mail");
  await page.getByLabel("Information", { exact: true }).selectOption("E-mails");
  await add(page, "Créer et revenir");
  await expect(page).toHaveURL(/\/comptes$/);
  expect(await page.evaluate(() => history.state.usr)).toMatchObject({ guard: expect.any(String) });
});

test("the others only read the guards", async ({ page, company }) => {
  const claire = await company.admin();
  const definition = { matching: "all", conditions: [{ type: "field", field: "name", is: "filled" }] };
  const guard = { labels: { fr: "Nommé" }, object: "account", definition };
  await claire.api("POST", "/guards", guard);
  const marc = await company.member(claire, "Marc Delage", ["accounts.read"]);
  await marc.open(page, "guards");
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Nouveau guard" })).toBeDisabled();
  await page.getByRole("link", { name: "Nommé" }).click();
  await expect(page.getByLabel("Comparaison")).toBeDisabled();
  await expect(page.getByRole("button", { name: "Enregistrer" })).toHaveCount(0);
});
