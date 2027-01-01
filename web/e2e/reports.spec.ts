/** The page of the reports: made by an administrator, read by each one with their own rights. */
import type { Page } from "@playwright/test";
import { expect, type Person, test } from "./company.ts";
import { information, placed, section, widget } from "./screens.ts";

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ deviceScaleFactor: folder ? 2 : 1 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png` });
}

const columns = (...keys: string[]) => ({ places: { columns: keys.flatMap(information) } });
const at = (key: string, name: string, from: string) => ({ ...placed(name, [], { from }), key });

/** « Prospect avec au moins un contact ». */
async function guard(admin: Person) {
  const conditions = [
    { type: "field", field: "status", is: "is", value: "prospect" },
    { type: "related", relation: "contacts", quantity: "some", matching: "all", conditions: [] },
  ];
  const definition = { matching: "all", conditions };
  await admin.api("POST", "/guards", { labels: { fr: "Suivis" }, object: "account", definition });
}

async function place(admin: Person, content: object[]) {
  const path = "/widgets/screens/reports/layout";
  const { version } = await admin.api<{ version: string | null }>("GET", path);
  const sections = [section("main", "full", content as Record<string, unknown>[])];
  await admin.api("PUT", path, { version, sections });
}

test("a report lists the records of its guard, sorts them all, and opens one", async ({
  page,
  browser,
  company,
}) => {
  const admin = await company.admin();
  const names = Array.from({ length: 27 }, (_, n) => `Compte ${String(n + 1).padStart(2, "0")}`);
  for (const name of names) {
    const { id } = await admin.account(name, { status: "prospect" });
    const contact = { first_name: "Awa", last_name: "Diallo" };
    await admin.api("POST", "/contacts", { contact, account: { account_id: id, job_title: null } });
  }
  await admin.account("Sans contact", { status: "prospect" });
  await guard(admin);
  const definition = { ...columns("name", "addresses.city", "status"), opens: true };
  await widget(admin, "Prospects du mois", "table", "account", { ...definition, guard: "suivis" });
  await widget(admin, "Tous les contacts", "table", "contact", columns("record.name"));
  await place(admin, [
    at("prospects", "prospects_du_mois", "account"),
    at("people", "tous_les_contacts", "contact"),
  ]);

  await admin.open(page, "comptes");
  await page.getByRole("link", { name: "Rapports" }).click();
  const report = page.getByRole("region", { name: "Prospects du mois" }).first();
  await expect(report).toContainText("27 comptes que vous avez le droit de voir");
  await expect(report).toContainText("Guard : Statut est Prospect et");
  const first = report.getByRole("row").nth(1);
  await expect(first).toContainText("Compte 01");
  await expect(report.getByRole("row")).toHaveCount(26);
  const name = report.getByRole("columnheader", { name: "Nom" });
  await expect(name).toHaveAttribute("aria-sort", "ascending");
  await shot(page, "rapport");
  await expect(report.getByRole("columnheader", { name: "Ville" }).getByRole("button")).toHaveCount(0);

  await name.getByRole("button").click();
  await expect(name).toHaveAttribute("aria-sort", "descending");
  await expect(first).toContainText("Compte 27");
  await report.getByRole("link", { name: "Suivant" }).click();
  await expect(first).toContainText("Compte 02");
  await expect(report.getByRole("row")).toHaveCount(3);
  const download = page.waitForEvent("download");
  await report.getByRole("button", { name: "Exporter : Prospects du mois" }).click();
  expect((await download).suggestedFilename()).toBe("Prospects du mois.xlsx");
  await report.getByRole("link", { name: "Compte 02" }).click();
  await expect(page.getByRole("heading", { name: "Compte 02" })).toBeVisible();

  // Without the right to see accounts, only the other one is there.
  const hugo = await company.member(admin, "Hugo", ["contacts.read"]);
  const his = await browser.newPage();
  await hugo.open(his, "rapports");
  const list = his.getByRole("navigation", { name: "Rapports" });
  await expect(list.getByRole("link")).toHaveCount(1);
  await expect(list).toContainText("Tous les contacts");
  await expect(his.getByRole("link", { name: "Personnaliser" })).toHaveCount(0);
  await expect(his.getByRole("button", { name: /^Exporter/ })).toHaveCount(0);
  await his.close();
});

test("without any record, the page says what the guard asks", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.account("Sans contact", { status: "prospect" });
  await guard(admin);
  const definition = { ...columns("name"), guard: "suivis" };
  await widget(admin, "Prospects du mois", "table", "account", definition);
  await place(admin, [at("prospects", "prospects_du_mois", "account")]);
  await admin.open(page, "rapports");
  const report = page.getByRole("region", { name: "Prospects du mois" });
  await expect(report.getByRole("heading", { name: "Aucune fiche à montrer" })).toBeVisible();
  await expect(report).toContainText("ne remplit ce guard : Statut est Prospect et");
  const exported = report.getByRole("button", { name: "Exporter : Prospects du mois" });
  await expect(exported).toHaveAttribute("aria-disabled", "true");
  await shot(page, "rapport-vide");
});

test("an administrator makes the first report from the page", async ({ page, browser, company }) => {
  const admin = await company.admin();
  await admin.account("Brasserie du Port");
  const hugo = await company.member(admin, "Hugo", ["accounts.read"]);
  const his = await browser.newPage();
  await hugo.open(his, "rapports");
  await expect(his.getByText("Un administrateur les crée")).toBeVisible();
  await expect(his.getByRole("link", { name: "Créer un rapport" })).toHaveCount(0);

  await admin.open(page, "rapports");
  await shot(page, "rapports-aucun");
  await page.getByRole("link", { name: "Créer un rapport" }).click();
  await expect(page.getByText("Vous personnalisez : Rapports.")).toBeVisible();
  await shot(page, "rapports-personnaliser");
  await page.getByRole("button", { name: "Ajouter dans « Section sans nom »" }).click();
  await page.getByRole("menuitem", { name: "Nouveau widget" }).click();
  // Only a table is a report.
  const forms = page.getByRole("radio");
  await expect(forms).toHaveCount(1);
  await page.getByRole("radio", { name: "Tableau" }).check();
  await page.getByRole("button", { name: "Continuer" }).click();
  await page.getByRole("radio", { name: "Module de base", exact: true }).check();
  await page.getByRole("radio", { name: "Compte", exact: true }).check();
  await page.getByRole("button", { name: "Continuer" }).click();
  await expect(page.getByText("Au plus", { exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Ajouter une information", exact: true }).first().click();
  await page.getByRole("menuitemcheckbox", { name: "Nom", exact: true }).click();
  await page.keyboard.press("Escape");
  await shot(page, "rapport-nouveau");
  await page.getByRole("button", { name: "Créer et revenir à la page" }).click();
  await expect(page.getByText("Vous personnalisez : Rapports.")).toBeVisible();
  await shot(page, "rapport-place");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Rapports" })).toBeVisible();
  await expect(page.getByRole("row", { name: /Brasserie du Port/ })).toBeVisible();

  await his.reload();
  await expect(his.getByRole("row", { name: /Brasserie du Port/ })).toBeVisible();
  // On a phone, the list is above and the page does not go sideways.
  await his.setViewportSize({ width: 390, height: 800 });
  const wide = await his.evaluate(() => document.documentElement.scrollWidth);
  expect(wide).toBeLessThanOrEqual(390);
  await shot(his, "rapport-telephone");
  await his.close();
});
