/** Saving from the pages of « Modules »: always at the top right, or with Ctrl+S. */
import type { Page } from "@playwright/test";
import { expect, type Person, test } from "./company.ts";
import { opened } from "./families.ts";
import { grid, information, line, simple, SLOW, subject, widget } from "./screens.ts";

const top = (page: Page) => page.locator(".save-place");
const save = (page: Page) => top(page).getByRole("button", { name: "Enregistrer", exact: true });
const saved = (page: Page) => top(page).getByRole("button", { name: "Enregistré", exact: true });
const TABLE = { places: { columns: information("record.name") } };

async function openWidget(claire: Person, page: Page, name: string) {
  await claire.open(page, "objets");
  await (await opened(page, "Widgets")).getByRole("link", { name, exact: true }).click(SLOW);
  await expect(subject(page)).toHaveText(name, SLOW);
}
const named = async (claire: Person) =>
  (await claire.api<{ labels: { fr: string } }[]>("GET", "/widgets")).map(({ labels }) => labels.fr);

test("le bouton est en haut à droite, et les touches font pareil", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await widget(claire, "Annuaire", "table", "contact", TABLE);
  await openWidget(claire, page, "Annuaire");

  await expect(saved(page)).toBeDisabled();
  await expect(grid(page).getByRole("button", { name: /^Enregistr/ })).toHaveCount(0);
  const { x, y, width } = (await saved(page).boundingBox())!;
  expect(x + width).toBeGreaterThan(page.viewportSize()!.width - 40);
  expect(y).toBeLessThan(40);

  await line(page, "Nom").fill("Collègues");
  await save(page).click();
  await expect(saved(page)).toBeVisible(SLOW);
  expect(await named(claire)).toContain("Collègues");

  // While typing, and the cursor stays there.
  await line(page, "Nom").fill("Bureau");
  await page.keyboard.press("Control+s");
  await expect(saved(page)).toBeVisible(SLOW);
  await expect(line(page, "Nom")).toBeFocused();
  expect(await named(claire)).toContain("Bureau");

  // What is typed in the preview is only kept once it is left.
  await page.locator(".widget-title").dblclick();
  await page.keyboard.type("Annuaire interne");
  await page.keyboard.press("Meta+s");
  await expect(line(page, "Nom")).toHaveValue("Annuaire interne");
  await expect(saved(page)).toBeVisible(SLOW);
  expect(await named(claire)).toContain("Annuaire interne");

  // Enter still does it.
  await line(page, "Nom").fill("Annuaire");
  await page.keyboard.press("Enter");
  await expect(saved(page)).toBeVisible(SLOW);

  // A question comes first.
  await line(page, "Nom").fill("Perdu");
  await grid(page).getByRole("button", { name: "Supprimer", exact: true }).click();
  await page.keyboard.press("Control+s");
  await page.getByRole("dialog").getByRole("button", { name: "Annuler" }).click();
  await expect(save(page)).toBeVisible();
  expect(await named(claire)).not.toContain("Perdu");
});

test("un refus se lit même si la grille était masquée, et Ctrl+S crée aussi", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await widget(claire, "Annuaire", "table", "contact", TABLE);
  await openWidget(claire, page, "Annuaire");
  await line(page, "Nom").fill("");
  await page.getByRole("button", { name: "Masquer la grille" }).click();
  await expect(line(page, "Nom")).toBeHidden();
  await page.keyboard.press("Control+s");
  await expect(line(page, "Nom")).toBeVisible(SLOW);
  await expect(grid(page).getByText("Donnez un titre.")).toBeVisible();

  await claire.open(page, "objets/presets/nouveau");
  const create = page.getByRole("button", { name: "Créer le preset" });
  await expect(create).toBeVisible(SLOW);
  await page.getByLabel("Nom du preset").fill("Clients");
  await expect(top(page).getByRole("button")).toHaveCount(0);
  await page.keyboard.press("Control+s");
  await expect(create).toHaveCount(0, SLOW);
  const made = await claire.api<{ labels: { fr: string } }[]>("GET", "/presets");
  expect(made.map(({ labels }) => labels.fr)).toEqual(["Clients"]);
});

test("sur un téléphone, le bouton reste en bas", async ({ company, page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const { claire } = await simple(company, page);
  const [{ id }] = (await claire.api<{ id: string }[]>("GET", "/widgets")) as [{ id: string }];
  await claire.open(page, `objets/widgets/${id}`);
  await expect(grid(page).getByRole("button", { name: "Enregistré", exact: true })).toBeVisible(SLOW);
  await expect(top(page)).toHaveCount(0);
});
