/** Lists and tables taken away in a file. */
import { readFileSync } from "node:fs";
import type { Download, Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { information, placed, section, widget } from "./screens.ts";

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ deviceScaleFactor: folder ? 2 : 1 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png` });
}

async function given(page: Page, click: () => Promise<void>): Promise<Download> {
  const [file] = await Promise.all([page.waitForEvent("download"), click()]);
  // Any file of this kind is an archive.
  expect(readFileSync(await file.path()).subarray(0, 2).toString()).toBe("PK");
  return file;
}

test("a list goes to a spreadsheet, without who people are unless it is asked", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  await admin.open(page, "contacts");
  const button = page.getByRole("button", { name: "Exporter : Contacts", exact: true });
  await expect(button).toHaveAttribute("aria-disabled", "true");
  await expect(button).toHaveAttribute("title", "Il n'y a rien à exporter.");

  const { id } = await admin.account("Brasserie du Port");
  const contact = { first_name: "Awa", last_name: "Diallo" };
  await admin.api("POST", "/contacts", { contact, account: { account_id: id, job_title: null } });
  await page.reload();
  await button.click();
  const dialog = page.getByRole("dialog", { name: "Exporter « Contacts »" });
  await expect(dialog).toContainText("colonnes sont marquées « RGPD »");
  const name = dialog.getByLabel("Garder « Contact »");
  await expect(name).not.toBeChecked();
  await name.check();
  await shot(page, "export-rgpd");
  const file = await given(page, () => dialog.getByRole("button", { name: "Télécharger" }).click());
  expect(file.suggestedFilename()).toBe("Contacts.xlsx");
  await expect(dialog).toHaveCount(0);

  // Without any such column, it goes at once. The trace says what was taken.
  await admin.open(page, "comptes");
  await expect(page.getByRole("link", { name: "Brasserie du Port" })).toBeVisible();
  await shot(page, "export-liste");
  await admin.open(page, "reglages/evenements");
  const line = page.getByRole("main").locator("ol > li").filter({ hasText: "Export vers un tableur" });
  await expect(line).toContainText("Claire Morvan");
  await expect(line).toContainText("Contacts");
  await line.getByRole("button", { name: "Voir le détail" }).click();
  await expect(line.getByRole("row", { name: "Lignes" })).toContainText("1");
  await expect(line.getByRole("row", { name: "Colonnes RGPD" })).toContainText("Contact");
  await shot(page, "export-journal");
});

test("a table on a page has its own button, for who has the right", async ({
  page,
  browser,
  company,
}) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  await admin.account("Hôtel des Dunes", { parent_id: id });
  await widget(admin, "Tous les comptes", "table", "account", {
    places: { columns: [...information("name"), ...information("status")] },
  });
  const [made] = await admin.api<{ key: string }[]>("GET", "/widgets");
  const path = "/widgets/screens/account/layout";
  const { version } = await admin.api<{ version: string }>("GET", path);
  const content = [placed(made!.key, [], { from: "account" })];
  await admin.api("PUT", path, { version, sections: [section("top", "full", content)] });
  await admin.open(page, `comptes/${id}`);
  await expect(page.getByRole("heading", { name: "Tous les comptes" })).toBeVisible();
  const button = page.getByRole("button", { name: "Exporter : Tous les comptes" });
  const file = await given(page, () => button.click());
  expect(file.suggestedFilename()).toBe("Tous les comptes.xlsx");
  await shot(page, "export-tableau");

  const hugo = await company.member(admin, "Hugo", ["accounts.read"]);
  const his = await browser.newPage();
  await hugo.open(his, "comptes");
  await expect(his.getByRole("link", { name: "Brasserie du Port" })).toBeVisible();
  await expect(his.getByRole("button", { name: /^Exporter/ })).toHaveCount(0);
  await his.close();
});

test("a list that is too long says so, and how to go on", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.account("Brasserie du Port");
  await page.route("**/views/account/export?*", async (route) => {
    const response = await route.fetch();
    const told = { reason: "too_many_lines", count: 82_410, most: 50_000 };
    await route.fulfill({ response, json: { ...(await response.json()), too_many: told } });
  });
  await admin.open(page, "comptes");
  await page.getByRole("button", { name: "Exporter : Comptes" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("l'export s'arrête à 50");
  await expect(dialog).toContainText("Ajoutez un filtre");
  await shot(page, "export-trop");
  await dialog.getByRole("button", { name: "Fermer" }).click();
  await expect(dialog).toHaveCount(0);
});
