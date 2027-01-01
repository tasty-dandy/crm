/** Setting a widget right where it is seen, in « Modules »: its menu, its name and its columns. */
import type { Locator, Page } from "@playwright/test";
import { expect, type Person, test } from "./company.ts";
import { opened } from "./families.ts";
import {
  grid,
  information,
  JOB_TITLE,
  line,
  people,
  press,
  simple,
  SLOW,
  subject,
  widget,
} from "./screens.ts";

const preview = (page: Page) => page.locator(".building .arrange-widget");
const title = (page: Page, name: string) => preview(page).getByRole("button", { name, exact: true });
const columns = (page: Page) => preview(page).getByRole("columnheader");
const plus = (page: Page) =>
  preview(page).getByRole("button", { name: "Ajouter une information", exact: true });
const box = (page: Page, name: string) =>
  page.getByRole("menuitemcheckbox", { name, exact: true });
const RIGHT = { button: "right" } as const;

async function openWidget(claire: Person, page: Page, name: string) {
  await claire.open(page, "objets");
  await (await opened(page, "Widgets")).getByRole("link", { name, exact: true }).click(SLOW);
  await expect(subject(page)).toHaveText(name, SLOW);
}

const TABLE = { places: { columns: [...information("record.name"), ...information(JOB_TITLE)] } };

/** Drops something on one end of something else. */
async function drop(what: Locator, on: Locator, end: "start" | "end") {
  const { width, height } = (await on.boundingBox())!;
  const at = (size: number) => (end === "start" ? 2 : size - 2);
  await what.dragTo(on, {
    // By its name, not by a button.
    sourcePosition: { x: 10, y: 10 },
    targetPosition: { x: at(width), y: at(height) },
  });
}

test("le clic droit renomme et supprime, le double-clic renomme sur place", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await widget(claire, "Annuaire", "table", "contact", TABLE);
  await openWidget(claire, page, "Annuaire");

  await title(page, "Annuaire").dblclick();
  const input = preview(page).getByRole("textbox", { name: "Nom" });
  await expect(input).toBeFocused();
  await input.fill("Perdu");
  await input.press("Escape");
  await expect(title(page, "Annuaire")).toBeFocused();
  // With the keyboard as well.
  await page.keyboard.press("F2");
  await input.fill("Équipe du compte");
  await input.press("Enter");
  await expect(title(page, "Équipe du compte")).toBeFocused();
  await expect(line(page, "Nom")).toHaveValue("Équipe du compte");

  // Nowhere inside is there another menu.
  await columns(page).first().click(RIGHT);
  const menu = page.getByRole("menu", { name: "Équipe du compte" });
  await expect(menu.getByRole("menuitem")).toHaveText(["Renommer", "Supprimer le widget"]);
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await preview(page).getByRole("cell").first().click({ ...RIGHT, force: true });
  await menu.getByRole("menuitem", { name: "Renommer" }).click();
  await input.fill("Collègues");
  await subject(page).click();
  await expect(title(page, "Collègues")).toBeVisible();
  await press(grid(page), "Enregistrer");
  await expect(grid(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  await title(page, "Collègues").click(RIGHT);
  await page.getByRole("menuitem", { name: "Supprimer le widget" }).click();
  const dialog = page.getByRole("dialog");
  await press(dialog, "Supprimer le widget");
  await expect(page).toHaveURL(/\/objets(\/|$)(?!widgets)/, SLOW);
  const left = await claire.api<{ labels: { fr: string } }[]>("GET", "/widgets");
  expect(left.map(({ labels }) => labels.fr)).not.toContain("Collègues");
});

test("« + » coche les colonnes, et glisser change leur ordre", async ({ company, page }) => {
  const { claire } = await simple(company, page);
  await widget(claire, "Annuaire", "table", "contact", TABLE);
  await openWidget(claire, page, "Annuaire");
  await expect(columns(page)).toHaveText(["Nom complet", "Fonction"]);

  await plus(page).click();
  await expect(box(page, "Nom complet")).toBeChecked();
  await expect(box(page, "Prénom")).not.toBeChecked();
  await box(page, "Prénom").click();
  // It stays open, to check several.
  await expect(box(page, "Prénom")).toBeChecked();
  await expect(columns(page)).toHaveText(["Nom complet", "Fonction", "Prénom"]);
  await box(page, "Nom complet").click();
  await box(page, "Fonction").click();
  // The last one stays: a table shows something.
  await expect(box(page, "Prénom")).toBeDisabled();
  await box(page, "Nom complet").click();
  await box(page, "Fonction").click();
  await plus(page).click();
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(columns(page)).toHaveText(["Prénom", "Nom complet", "Fonction"]);

  await drop(columns(page).nth(2), columns(page).nth(0), "start");
  await expect(columns(page)).toHaveText(["Fonction", "Prénom", "Nom complet"]);
  await expect(preview(page).getByRole("row", { name: /Comptable/ })).toHaveText(
    /^Comptable.*Hugo.*Hugo Denis$/,
  );
  // The lines of the grid as well.
  const lines = grid(page).locator(".arrange-several li");
  await expect(lines).toContainText(["Fonction", "Prénom", "Nom complet"]);
  await lines.last().scrollIntoViewIfNeeded();
  await drop(lines.nth(0), lines.nth(2), "end");
  await expect(columns(page)).toHaveText(["Prénom", "Nom complet", "Fonction"]);
  await press(grid(page), "Enregistrer");
  await expect(grid(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await page.reload();
  await expect(columns(page)).toHaveText(["Prénom", "Nom complet", "Fonction"], SLOW);
});

test("un tableau sans fiche montre ses colonnes, et la traduction affichée se renomme", async ({
  company,
  page,
}) => {
  const claire = await company.admin();
  await claire.api("PUT", "/tenant/cultures", { cultures: ["fr-FR", "en-GB"], culture: "en-GB" });
  await claire.account("Brasserie du Quai", { status: "customer" });
  await claire.api("POST", "/widgets", {
    labels: { en: "People", fr: "Équipe" },
    component: "table",
    object: "contact",
    definition: TABLE,
  });
  await openWidget(claire, page, "Équipe");
  await expect(preview(page)).toContainText("Rien à afficher.", SLOW);
  await drop(columns(page).nth(1), columns(page).nth(0), "start");
  await expect(columns(page)).toHaveText(["Fonction", "Nom complet"]);

  await title(page, "Équipe").dblclick();
  await preview(page).getByRole("textbox", { name: "Nom" }).fill("Collègues");
  await page.keyboard.press("Enter");
  await expect(line(page, "Français")).toHaveValue("Collègues");
  await expect(line(page, "Nom")).toHaveValue("People");
});

test("réglages verrouillés, le widget ne se règle pas sur place", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await people(claire, quai.id, [["Hugo", "Denis", "Comptable"]]);
  await widget(claire, "Annuaire", "table", "contact", TABLE);
  company.sql("UPDATE kernel.settings_lock SET locked = true");
  await openWidget(claire, page, "Annuaire");
  await expect(preview(page).getByRole("table")).toContainText("Hugo Denis", SLOW);
  await expect(title(page, "Annuaire")).toHaveCount(0);
  await expect(plus(page)).toHaveCount(0);
  await expect(preview(page).locator("[draggable=true]")).toHaveCount(0);
  await preview(page).click(RIGHT);
  await expect(page.getByRole("menu")).toHaveCount(0);
});
