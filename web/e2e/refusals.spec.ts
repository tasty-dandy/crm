import type { Page } from "@playwright/test";
import { expect, nameIt, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const gridOf = (page: Page) => page.locator(".pg");
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

const blocked = {
  key: "blocked",
  labels: { fr: "Client bloqué" },
  object: "account",
  definition: {
    matching: "all",
    conditions: [{ type: "field", field: "status", is: "is", value: "inactive" }],
  },
};

test("a rule refuses to change some accounts, and someone goes on by saying why", async ({
  page,
  company,
}) => {
  test.slow();
  const admin = await company.admin();
  await admin.api("POST", "/guards", blocked);
  const input = { name: "Hôtel des Lilas", status: "inactive" };
  const account = await admin.api("POST", "/accounts", input);

  // From the grid of the object.
  await admin.open(page, "objets/account");
  await shows(page, "Comptes");
  const grid = gridOf(page);
  await expect(grid.getByText("Aucune règle.")).toBeVisible();
  await grid.getByRole("button", { name: "Ajouter une règle" }).click();
  await shows(page, "Ajouter une règle");
  await nameIt(page, "Ancien client", "Former customer");
  await page.getByLabel("Action", { exact: true }).selectOption("Modifier");
  const fields = grid.getByRole("group", { name: "Seulement ces champs" });
  await expect(fields.getByLabel("Statut")).toBeVisible();
  await page.getByLabel("Refuser si").selectOption("Client bloqué");
  await expect(grid.getByText("plus personne ne pourra le corriger")).toBeVisible();
  await shot(page, "refusal-stuck");
  await fields.getByLabel("Nom", { exact: true }).check();
  await expect(grid.getByText("plus personne ne pourra le corriger")).toHaveCount(0);
  await page.getByLabel("Message", { exact: true }).fill("Ce client ne change plus de nom.");
  await grid.getByRole("group", { name: "Qui peut passer outre" }).getByLabel("Administrateur").check();
  await grid.getByRole("button", { name: "Ajouter la règle" }).click();
  await expect(grid.getByText("La règle « Ancien client » est ajoutée.")).toBeVisible(SLOW);
  await shot(page, "refusal-rule");
  await admin.open(page, "objets/account");
  await shows(page, "Comptes");
  await expect(grid.getByText("Modifier, refusé si « Client bloqué »")).toBeVisible();
  await shot(page, "refusal-object");

  // What is typed stays there.
  await admin.open(page, `comptes/${account.id}/modifier`);
  const name = page.getByLabel("Nom", { exact: true });
  await name.fill("Hôtel des Roses");
  const save = page.getByRole("button", { name: "Enregistrer la fiche" });
  await save.click();
  const refused = page.getByRole("alert");
  await expect(refused).toContainText("Ce client ne change plus de nom.");
  await expect(name).toHaveValue("Hôtel des Roses");
  await shot(page, "refusal-refused");
  // Something else is sent first.
  const override = refused.getByRole("button", { name: "Passer outre…" });
  await expect(override).toBeVisible();
  await name.fill("Hôtel des Tulipes");
  await expect(override).toHaveCount(0);
  await save.click();
  await override.click();
  const dialog = page.getByRole("dialog", { name: "Modifier quand même ?" });
  await expect(dialog.getByText("Règle : Ancien client")).toBeVisible();
  await dialog.getByRole("button", { name: "Modifier quand même" }).click();
  await expect(dialog.getByText("À remplir")).toBeVisible();
  await dialog.getByLabel("Motif").fill("Accord du siège");
  await shot(page, "refusal-override");
  await dialog.getByRole("button", { name: "Modifier quand même" }).click();
  await expect(page.getByRole("heading", { name: "Hôtel des Tulipes" })).toBeVisible(SLOW);
  await expect(page.getByText("a passé outre la règle « Ancien client »")).toBeVisible();
  await expect(page.getByText("Accord du siège")).toBeVisible();
  await shot(page, "refusal-history");

  // Nobody else does.
  const paul = await company.member(admin, "Paul Renard", ["accounts.write"]);
  await page.evaluate(() => sessionStorage.clear());
  const other = await page.context().browser()!.newPage({ baseURL: new URL(page.url()).origin, locale: "fr-FR" });
  await paul.open(other, `comptes/${account.id}/modifier`);
  await other.getByLabel("Nom", { exact: true }).fill("Hôtel");
  await other.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(other.getByRole("alert")).toContainText("Ce client ne change plus de nom.");
  await expect(other.getByRole("button", { name: "Passer outre…" })).toHaveCount(0);
  await other.close();
});
