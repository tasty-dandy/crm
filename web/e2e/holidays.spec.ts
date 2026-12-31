import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: only who created it administers the countries.
const ADDRESS = "127.0.0.1:3113";
let stop: () => void;

test.beforeAll(async () => {
  stop = await startEmpty("holidays", ADDRESS, { CRM_SECRET_KEY: "ab".repeat(32) });
});

test.afterAll(() => stop());

async function openCountry(page: Page, name: string) {
  await page.getByRole("searchbox").fill(name);
  await page.getByRole("button", { name: `Jours fériés : ${name}` }).click();
  return page.getByRole("dialog", { name: `Jours fériés : ${name}` });
}

test("the holidays of a country are in a calendar", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-03-30T10:00:00"));
  await page.goto(`http://${ADDRESS}/`);
  await page.getByLabel("Votre nom").fill("Gaëlle Bertin");
  await page.getByLabel("E-mail").fill("gaelle@crm.test");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(page.getByRole("heading", { name: "Bonjour Gaëlle" })).toBeVisible();
  await page.goto(`http://${ADDRESS}/administration/pays`);

  // It opens on the next day off.
  const macao = await openCountry(page, "R.A.S. chinoise de Macao");
  await expect(macao.getByText("20 jours fériés")).toBeVisible();
  await expect(macao.getByText("Obligatoire : 10")).toBeVisible();
  await expect(macao.getByText("Optionnel : 10")).toBeVisible();
  const panel = macao.locator(".holiday-day");
  await expect(panel).toContainText("Vendredi 3 avril 2026Vendredi saintOptionnel");
  await macao.getByRole("button", { name: /^Vendredi 1er mai 2026/ }).click();
  await expect(panel).toContainText("Fête du TravailObligatoireJour chômé pour tous.");

  // The keys go from day to day, and Enter chooses.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowRight");
  await expect(macao.getByRole("button", { name: "Samedi 9 mai 2026", exact: true })).toBeFocused();
  await expect(panel).toContainText("Fête du Travail");
  await page.keyboard.press("Enter");
  await expect(panel).toContainText("Samedi 9 mai 2026Jour ordinaire");
  // A single stop for the Tab key.
  await page.keyboard.press("Tab");
  await expect(macao.getByRole("button", { name: "Fermer" })).toBeFocused();

  // Another year opens on its first day off.
  await macao.getByRole("button", { name: "Année suivante" }).click();
  await expect(panel).toContainText("Vendredi 1er janvier 2027Jour de l'An");
  await macao.getByRole("button", { name: "Fermer" }).click();
  await expect(macao).toBeHidden();

  // What some regions do otherwise.
  const france = await openCountry(page, "France");
  await expect(france.getByText("11 jours fériés")).toBeVisible();
  await france.getByRole("button", { name: "Lundi 6 avril 2026, Lundi de Pâques, optionnel" }).click();
  await expect(france.getByText("Obligatoire dans les régions 57, 67 et 68.")).toBeVisible();
  await france.getByRole("button", { name: /^Vendredi 3 avril 2026/ }).click();
  await expect(france.getByText("Seulement dans les régions 57, 67 et 68.")).toBeVisible();
  await france.getByRole("button", { name: /Dimanche de Pâques, non chômé$/ }).click();
  await expect(france.getByText("Fête sans jour de congé.")).toBeVisible();
  await france.getByRole("button", { name: "Fermer" }).click();

  // A day off that is moved is on both dates.
  const brunei = await openCountry(page, "Brunei");
  await brunei.getByRole("button", { name: /^Dimanche 31 mai 2026/ }).click();
  await expect(brunei.getByText("Chômé le lundi 1er juin à la place.")).toBeVisible();
  await brunei.getByRole("button", { name: /^Lundi 1er juin 2026/ }).click();
  await expect(brunei.getByText("Fête du dimanche 31 mai.")).toBeVisible();
  await brunei.getByRole("button", { name: "Fermer" }).click();

  // Nothing optional, nothing told about it.
  const germany = await openCountry(page, "Allemagne");
  await expect(germany.getByText(/Obligatoire\s: \d+$/)).toBeVisible();
  await expect(germany.getByText(/Optionnel/)).toHaveCount(0);
  await germany.getByRole("button", { name: "Fermer" }).click();

  // On a phone, one month at a time, even from one year to another.
  await page.setViewportSize({ width: 390, height: 844 });
  const phone = await openCountry(page, "Suisse");
  await expect(phone.getByText("Avril 2026", { exact: true })).toBeVisible();
  await expect(phone.getByRole("group")).toHaveCount(1);
  for (let month = 0; month < 4; month++) {
    await phone.getByRole("button", { name: "Mois précédent" }).click();
  }
  await expect(phone.getByText("Décembre 2025", { exact: true })).toBeVisible();
  const fits = await page.evaluate(() => {
    const dialog = document.querySelector("dialog")!;
    return dialog.scrollWidth <= dialog.clientWidth && document.body.scrollWidth <= innerWidth;
  });
  expect(fits).toBe(true);
});
