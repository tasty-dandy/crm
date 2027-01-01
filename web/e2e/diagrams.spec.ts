import { expect, nameIt, test } from "./company.ts";

const GOOD = "flowchart LR\n  A[Demande] --> B{Urgent ?}\n  B -->|oui| C[Appeler]\n  B -->|non| D[Planifier]";

test("un champ texte a un format, et un schéma Mermaid se dessine", async ({ company, page }) => {
  test.slow();
  const claire = await company.admin();
  const problems: string[] = [];
  page.on("console", (one) => one.type() === "error" && problems.push(one.text()));

  // The format comes under the type, and only for a text.
  await claire.open(page, "objets/account");
  await page.getByRole("button", { name: "Ajouter un champ", exact: true }).first().click();
  const grid = page.locator(".pg");
  const typed = (name: string) => grid.getByLabel(name, { exact: true });
  await expect(typed("Format")).toHaveValue("single_line");
  await typed("Type").selectOption("Nombre");
  await expect(typed("Format")).toHaveCount(0);
  await typed("Type").selectOption("Texte");
  await expect(typed("Norme")).toBeVisible();
  await typed("Format").selectOption("Schéma Mermaid");
  await expect(typed("Norme")).toHaveCount(0);
  await nameIt(page, "Parcours", "Journey");
  await grid.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(grid.getByText("Le champ « Parcours » est créé.")).toBeVisible();
  await expect(typed("Format")).toHaveValue("mermaid");

  // Typed on a record, it shows at once. A mistake says where it is, and blocks nothing.
  const made = await claire.account("Morel");
  await claire.open(page, `comptes/${made.id}/modifier`);
  const text = page.getByLabel(/^Parcours/);
  await text.fill("flowchart LR\n  A --");
  await expect(page.getByText("vérifiez la ligne 2")).toBeVisible();
  await text.fill(GOOD);
  const drawn = page.getByRole("img", { name: "Schéma : Parcours" });
  await expect(drawn).toBeVisible();
  await page.screenshot({ path: "test-results/diagram-edit.png", fullPage: true });
  await page.getByRole("button", { name: "Enregistrer la fiche", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Morel", exact: true })).toBeVisible();
  await expect(drawn).toBeVisible();
  // Really drawn, and not a broken image.
  const width = await drawn.evaluate((image) => (image as HTMLImageElement).naturalWidth);
  expect(width).toBeGreaterThan(200);
  await page.screenshot({ path: "test-results/diagram-view.png", fullPage: true });
  expect(problems).toEqual([]);
});

test("un écran dont le fichier a changé se recharge tout seul", async ({ company, page }) => {
  const claire = await company.admin();
  await claire.open(page, "comptes");
  await expect(page.getByRole("heading", { name: "Comptes", exact: true })).toBeVisible();
  // As if the CRM had just been updated: this file is not there any more.
  let missing = 0;
  await page.route("**/assets/ObjectsPage-*.js", (route) =>
    missing++ === 0 ? route.fulfill({ status: 404 }) : route.continue(),
  );
  await page.getByRole("link", { name: "Modules", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Modules", exact: true })).toBeVisible();
  await expect(page.getByText("Impossible d'afficher cette page")).toHaveCount(0);
  expect(missing).toBeGreaterThan(1);
});
