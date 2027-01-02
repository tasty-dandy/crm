import { addProperty, expect, test } from "./company.ts";
import { familyOf, opened } from "./families.ts";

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
  const objects = page.getByRole("navigation", { name: "Objets", exact: true });
  await expect(objects.getByRole("link", { name: "Compte" })).toHaveAttribute("aria-current", "true");
  await expect(page.getByRole("button", { name: "Actions" })).toBeVisible();

  // The addresses kept from before.
  await claire.open(page, `objets/account/tables/accounts.accounts/champs/${staff}`);
  await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Effectif");
  await claire.open(page, `objets/guards/${large}`);
  await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Grand compte");
});

test("the column of a module holds in families, that stay as they were left", async ({
  page,
  company,
}) => {
  const claire = await company.admin();
  const filled = { type: "field", field: "website", is: "filled" };
  const definition = { matching: "all", conditions: [filled] };
  const guard = { labels: { fr: "A un site" }, object: "account", definition };
  const { id } = await claire.api("POST", "/guards", guard);
  await claire.open(page, "objets/account");
  await expect(page.locator(".objects-group > h2")).toHaveText([
    "Données",
    "Écrans",
    "Automatismes",
    "Commun à toute l'entreprise",
  ]);
  const line = (name: string) => familyOf(page, name).locator("button[aria-expanded]");
  await expect(line("Objets")).toHaveAttribute("aria-expanded", "true");
  await expect(line("Pages")).toHaveAttribute("aria-expanded", "true");
  await expect(line("Widgets")).toHaveAttribute("aria-expanded", "false");
  await expect(line("Guards")).toHaveText(/Guards\s*1/);

  // Even what is on the screen can be closed.
  await line("Objets").click();
  await expect(familyOf(page, "Objets").getByRole("link", { name: "Compte" })).toBeHidden();
  await line("Pages").click();
  await opened(page, "Guards");
  await page.reload();
  await expect(line("Pages")).toHaveAttribute("aria-expanded", "false");
  await expect(line("Guards")).toHaveAttribute("aria-expanded", "true");
  // It opens on what is shown.
  await expect(line("Objets")).toHaveAttribute("aria-expanded", "true");

  const guards = familyOf(page, "Guards");
  await guards.getByRole("link", { name: "A un site" }).click();
  await expect(page).toHaveURL(new RegExp(`/objets/guards/${id}$`));
  await expect(guards.getByRole("link", { name: "A un site" })).toHaveAttribute("aria-current", "true");
  await guards.getByRole("link", { name: "Voir la liste" }).click();
  await expect(page).toHaveURL(/\/objets\/guards$/);
  await line("Guards").click();
  await claire.open(page, `objets/guards/${id}`);
  await expect(line("Guards")).toHaveAttribute("aria-expanded", "true");
});

test("what a family is for is told once the mouse stays still on it", async ({ page, company }) => {
  const claire = await company.admin();
  await claire.open(page, "objets/account");
  const guards = await opened(page, "Guards");
  const line = guards.locator("button[aria-expanded]");
  const hint = guards.getByRole("tooltip");
  // It no longer takes room under the name.
  await expect(guards.getByText("Rien pour l'instant")).toBeVisible();
  await expect(guards.getByRole("paragraph").filter({ hasText: "Un guard est" })).toBeHidden();

  const { x, y } = (await line.boundingBox())!;
  // As long as the mouse moves, nothing comes.
  for (let step = 0; step < 6; step++) {
    await page.mouse.move(x + 20 + step * 5, y + 10);
    await page.waitForTimeout(500);
    await expect(hint).toBeHidden();
  }
  await expect(hint).toBeVisible();
  await expect(hint).toContainText("Un guard est une condition");
  await page.mouse.move(x + 600, y);
  await expect(hint).toBeHidden();

  // With the keyboard, and it can be put away.
  await familyOf(page, "Widgets").locator("button[aria-expanded]").focus();
  while (!(await line.evaluate((button) => button === document.activeElement)))
    await page.keyboard.press("Tab");
  await expect(hint).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(hint).toBeHidden();
});
