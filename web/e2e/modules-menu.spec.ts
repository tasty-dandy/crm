import { addProperty, expect, test } from "./company.ts";

test("the menu « Modules » opens on the base module and its objects", async ({ page, company }) => {
  const claire = await company.admin();
  const field = { key: "staff", type: "number", labels: { fr: "Effectif" } };
  const { id: staff } = await addProperty(claire, field);
  const filled = { type: "field", field: "extended.staff", is: "filled" };
  const definition = { matching: "all", conditions: [filled] };
  const guard = { labels: { fr: "Grand compte" }, object: "account", definition };
  const { id: large } = await claire.api("POST", "/guards", guard);

  await claire.open(page, "comptes");
  await page.getByRole("link", { name: "Modules", exact: true }).click();
  await expect(page.getByRole("link", { name: "Objets" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Modules", exact: true })).toBeVisible();
  await expect(page).toHaveTitle(/^Modules/);
  const module = page.getByRole("combobox", { name: "Module", exact: true });
  await expect(module.locator("option:checked")).toHaveText("Module de base");
  const objects = page.getByRole("navigation", { name: "Ses objets" });
  await expect(objects.getByRole("link", { name: "Compte" })).toHaveAttribute("aria-current", "true");
  await expect(page.getByRole("button", { name: "Ajouter un champ" })).toBeVisible();

  // The addresses kept from before.
  await claire.open(page, `objets/account/tables/accounts.accounts/champs/${staff}`);
  await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Effectif");
  await claire.open(page, `objets/guards/${large}`);
  await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Grand compte");
});
