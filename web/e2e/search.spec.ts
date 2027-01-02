/** The search of the whole CRM, from any screen. */
import type { Page } from "@playwright/test";
import { expect, type Person, test } from "./company.ts";

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png` });
}

const searchIn = (page: Page) => page.getByRole("dialog", { name: "Rechercher dans le CRM" });
const inputOf = (page: Page) => page.getByRole("combobox", { name: "Rechercher une fiche ou un écran" });
const lines = (page: Page) => searchIn(page).getByRole("option");
const chosen = (page: Page) => searchIn(page).getByRole("option", { selected: true });
const preview = (page: Page) => searchIn(page).getByRole("region", { name: "Aperçu" });

const searched = (admin: Person, field: string) =>
  admin.api("PUT", `/schemas/searchable/${field}`, { searchable: true });
const contact = (admin: Person, first_name: string, last_name: string, email: string) =>
  admin.api("POST", "/contacts", {
    contact: { first_name, last_name },
    emails: [{ kind: "work", value: email }],
    phones: [{ kind: "mobile", value: "06 12 34 56 78" }],
  });

/** Its keys work as soon as the menu is there. */
async function opens(page: Page) {
  await expect(page.getByRole("button", { name: "Rechercher", exact: true })).toBeVisible();
  await page.keyboard.press("Control+k");
}

test("a record is found and opened with the keys alone", async ({ page, company }) => {
  const admin = await company.admin();
  for (const field of ["accounts.accounts/name", "contacts.contacts/last_name", "contacts.emails/value", "contacts.phones/value"]) {
    await searched(admin, field);
  }
  for (let n = 10; n < 22; n++) await admin.account(`Morel ${n}`);
  await contact(admin, "Claire", "Martin", "claire.morel@exemple.fr");
  await admin.open(page, "comptes/nouveau");
  await page.getByLabel("Nom").fill("En cours");

  // The screen is as it was once the window is closed.
  await page.keyboard.press("Control+k");
  await expect(inputOf(page)).toBeFocused();
  await expect(searchIn(page).getByText("Tapez un nom")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(searchIn(page)).toBeHidden();
  await expect(page.getByLabel("Nom")).toHaveValue("En cours");
  await page.keyboard.press("Alt+k");

  await inputOf(page).pressSequentially("MOREL");
  await expect(lines(page)).toHaveCount(10);
  await expect(searchIn(page).getByText("1 à 10 sur 13")).toBeVisible();
  await expect(searchIn(page).getByRole("button", { name: "Tout 13" })).toHaveAttribute("aria-pressed", "true");
  await expect(chosen(page)).toContainText("Morel 10");
  await expect(preview(page).getByRole("heading", { name: "Morel 10" })).toBeVisible();
  await expect(preview(page).getByText("Prospect")).toBeVisible();
  await shot(page, "search-results");
  await page.keyboard.press("ArrowDown");
  await expect(chosen(page)).toContainText("Morel 11");
  await expect(preview(page).getByRole("heading", { name: "Morel 11" })).toBeVisible();
  await expect(inputOf(page)).toBeFocused();
  await page.keyboard.press("PageDown");
  await expect(searchIn(page).getByText("11 à 13 sur 13")).toBeVisible();
  await expect(lines(page)).toHaveCount(3);

  // One type alone, then all of them again when it has nothing more.
  await searchIn(page).getByRole("button", { name: "Contacts 1" }).click();
  await expect(lines(page)).toHaveCount(1);
  await expect(chosen(page)).toContainText("Claire Martin");
  await expect(chosen(page).locator("mark")).toHaveText("morel");
  await expect(inputOf(page)).toBeFocused();
  await inputOf(page).fill("morel 13");
  await expect(lines(page)).toHaveCount(1);
  await expect(searchIn(page).getByRole("button", { name: "Tout 1" })).toHaveAttribute("aria-pressed", "true");
  await inputOf(page).fill("0612345678");
  await expect(chosen(page)).toContainText("06 12 34 56 78");
  await expect(preview(page).getByText("claire.morel@exemple.fr")).toBeVisible();
  await shot(page, "search-preview");

  // What was being typed is not lost without a word.
  await page.keyboard.press("Enter");
  await expect(searchIn(page)).toBeHidden();
  const question = page.getByRole("dialog");
  await expect(question).toBeVisible();
  await question.getByRole("button", { name: /Quitter/ }).click();
  await expect(page.getByRole("heading", { name: "Claire Martin" })).toBeVisible();

  // It is now among the last ones that were opened.
  await page.getByRole("button", { name: "Rechercher", exact: true }).click();
  await expect(searchIn(page).getByRole("heading", { name: "Ouvertes récemment" })).toBeVisible();
  await expect(lines(page)).toHaveCount(1);
  await shot(page, "search-recent");
  await inputOf(page).fill("zzz");
  await expect(searchIn(page).getByText("Rien ne correspond à « zzz ».")).toBeVisible();
});

test("the screens are found too, but only those that one may open", async ({ page, browser, company }) => {
  const admin = await company.admin();
  const paul = await company.member(admin, "Paul", ["accounts.read"]);
  await admin.account("Rolland");
  await admin.open(page, "comptes");
  await opens(page);
  await inputOf(page).fill("rol");
  await expect(chosen(page)).toContainText("Écran · Réglages › Rôles");
  await expect(searchIn(page).getByText("Aucune fiche n'est encore trouvable.")).toBeVisible();
  await shot(page, "search-unset");
  await searched(admin, "accounts.accounts/name");
  // Its name starts with what is typed: before the records, once these are looked through.
  await expect(async () => {
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+k");
    await inputOf(page).fill("rol");
    await expect(lines(page)).toHaveCount(2, { timeout: 1_000 });
  }).toPass();
  await expect(lines(page).first()).toContainText("Rôles");
  await expect(preview(page).getByText("Réglages › Rôles")).toBeVisible();
  await searchIn(page).getByRole("button", { name: "Écrans 1" }).click();
  await expect(lines(page)).toHaveCount(1);
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/reglages\/roles$/);

  const other = await (await browser.newContext({ viewport: { width: 390, height: 800 } })).newPage();
  await paul.open(other, "comptes");
  await other.getByRole("button", { name: "Rechercher", exact: true }).click();
  await inputOf(other).fill("rol");
  await expect(lines(other)).toHaveCount(1);
  await expect(lines(other).first()).toContainText("Rolland");
  // On a phone, only the results.
  await expect(preview(other)).toBeHidden();
  await shot(other, "search-phone");
  await lines(other).first().click();
  await expect(other.getByRole("heading", { name: "Rolland" })).toBeVisible();
});

test("a failure is told, and an old answer never replaces a new one", async ({ page, company }) => {
  const admin = await company.admin();
  await searched(admin, "accounts.accounts/name");
  await admin.account("Brasserie");
  await admin.account("Taverne");
  await admin.open(page, "comptes");
  let broken = true;
  await page.route(/\/api\/search\?/, async (route) => {
    const text = new URL(route.request().url()).searchParams.get("text");
    if (text === "taverne" && broken) return route.fulfill({ status: 409, body: "no" });
    // The first word takes longer than the second one.
    if (text === "bra") await new Promise((resolve) => setTimeout(resolve, 1500));
    return route.continue().catch(() => undefined);
  });
  await opens(page);
  await inputOf(page).fill("bra");
  const asked = page.waitForRequest(/text=bra/);
  await asked;
  await inputOf(page).fill("taverne");
  await expect(searchIn(page).getByRole("alert")).toBeVisible();
  broken = false;
  await searchIn(page).getByRole("button", { name: "Réessayer" }).click();
  await expect(chosen(page)).toContainText("Taverne");
  await page.waitForTimeout(1600);
  await expect(lines(page)).toHaveCount(1);
  await expect(chosen(page)).toContainText("Taverne");
});

test("the fields that are searched are chosen in their grid", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "objets/account/tables/accounts.accounts/champs/name");
  const box = page.getByLabel("Trouvable dans la recherche globale");
  await expect(box).toHaveValue("false", { timeout: 30_000 });
  await box.selectOption("Oui");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  const diagram = page.getByRole("region", { name: /^Diagramme/ });
  await expect(diagram.getByRole("button", { name: /^Nom .*Trouvable dans la recherche globale/ })).toBeVisible();
  await shot(page, "search-field");
  const { supplied } = await admin.api<{
    supplied: Record<string, Record<string, { searchable: boolean }>>;
  }>("GET", "/schemas/searchable");
  expect(supplied["accounts.accounts"]!["name"]!.searchable).toBe(true);
});
