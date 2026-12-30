import { expect, test } from "./company.ts";

test("going through an object with the mouse", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const grid = page.locator(".pg");
  await expect(page.getByLabel("Module", { exact: true }).getByRole("option")).toHaveText([
    "Module de base",
  ]);
  await expect(diagram.getByRole("group")).toHaveCount(5);

  // A field of the CRM is only read.
  await diagram.getByRole("button", { name: "Secteur Liste", exact: true }).click();
  await expect(grid.getByText("Champ du CRM")).toBeVisible();
  await expect(grid.getByRole("textbox")).toHaveCount(0);
  await grid.getByRole("button", { name: "Comptes → Secteurs d'activité" }).click();
  await expect(grid.getByText("1 secteur d'activité au plus")).toBeVisible();
  await expect(grid.getByText("Plusieurs comptes")).toBeVisible();

  const link = diagram.getByRole("button", { name: "Adresses → Types d'adresse" });
  await expect(link).toHaveAttribute("aria-pressed", "false");
  const line = (await link.locator("path").first().boundingBox())!;
  // On the vertical part of the line.
  await page.mouse.click(line.x + line.width, line.y + line.height / 2);
  await expect(page).toHaveURL(/liaisons\/accounts\.addresses\.kind$/);
  await expect(link).toHaveAttribute("aria-pressed", "true");
  await grid.getByRole("button", { name: "Ouvrir Types d'adresse" }).click();
  await expect(grid.getByText("Liste de valeurs")).toBeVisible();

  // The links are followed from the grid too, the one of a table with itself included.
  await diagram.getByRole("button", { name: "Comptes, Objet" }).click();
  await grid.getByRole("button", { name: "Groupe" }).click();
  await expect(page.getByRole("heading", { name: "Comptes → Comptes" })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole("heading", { name: "Comptes", exact: true })).toBeVisible();

  // What the CRM guarantees about a table.
  const standard = grid.locator(".pg-line", { hasText: "Standard" });
  await expect(standard).toContainText("Objet");
  await diagram.getByRole("button", { name: "Adresses, Table liée" }).click();
  await expect(page.getByRole("heading", { name: "Adresses", exact: true })).toBeVisible();
  await expect(standard).toContainText("Table liée");

  await page.getByRole("link", { name: "Contact", exact: true }).click();
  await expect(page.getByRole("region", { name: "Diagramme de l'objet Contact" })).toBeVisible();
  await page.goto(`/${company.slug}/objets/inconnu`);
  await expect(page.getByRole("heading", { name: "Cette page n'existe pas" })).toBeVisible();
});

test("going through an object with the keyboard", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const table = diagram.getByRole("button", { name: "Comptes, Objet" });
  await table.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(diagram.getByRole("button", { name: "Statut Choix" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Statut" })).toBeVisible();
  // The focus stays in the diagram, on what was chosen.
  await expect(diagram.getByRole("button", { name: "Statut Choix" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(diagram.getByRole("button", { name: "Contacts, Objet" })).toBeFocused();

  const link = diagram.getByRole("button", { name: "Comptes → Secteurs d'activité" });
  await link.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Comptes → Secteurs d'activité" })).toBeVisible();
  // In the grid, the focus goes to what a button opens.
  await page.getByRole("button", { name: "Ouvrir Secteurs d'activité" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Secteurs d'activité" })).toBeFocused();

  const size = diagram.getByRole("button", { name: /revenir à la taille normale/ });
  const fitted = (await size.textContent())!;
  await diagram.getByRole("button", { name: "Agrandir" }).click();
  await expect(size).not.toHaveText(fitted);
  await size.click();
  await expect(size).toHaveText(fitted);
});

test("on a phone, the grid is below the diagram", async ({ page, company }) => {
  const admin = await company.admin();
  await page.setViewportSize({ width: 390, height: 844 });
  await admin.open(page, "objets");
  await page.getByRole("button", { name: "Statut Choix" }).click();
  await expect(page.getByRole("heading", { name: "Statut" })).toBeInViewport();
});

test("settings locked: nothing changes, and where they do is told", async ({ page, company }) => {
  const admin = await company.admin();
  await page.route("**/api/auth/access/*", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), settings_locked: true } });
  });
  await admin.open(page, "objets/account/tables/accounts.address_types");
  await expect(page.getByText("Ajoutez la valeur dans un environnement de test")).toBeVisible();
  await expect(page.getByRole("button", { name: "Ajouter une valeur" })).toHaveCount(0);
  await expect(
    page.locator(".pg").getByRole("link", { name: "Voir les environnements" }),
  ).toHaveAttribute("href", `/${company.slug}/reglages/environnements`);
});
