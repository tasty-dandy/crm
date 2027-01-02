import type { Page } from "@playwright/test";
import { addProperty, expect, type Person, test } from "./company.ts";

async function shot(page: Page, name: string) {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

/** « Brasserie du Quai » and « Le Quai », with an address in common. */
async function two(admin: Person) {
  await addProperty(admin, { key: "tags", labels: { fr: "Étiquettes" }, type: "text", multiple: true });
  const quai = await admin.account("Brasserie du Quai", { extended: { tags: ["Bar", "Terrasse"] } });
  const other = await admin.account("Le Quai", {
    website: "https://lequai.example",
    extended: { tags: ["Terrasse", "Quai"] },
  });
  const address = (of: string, city: string, line1: string) =>
    admin.api("POST", `/accounts/${of}/addresses`, {
      kind: "billing",
      line1,
      postal_code: "69001",
      city,
      country: "FR",
      is_primary: false,
    });
  await address(quai.id, "Lyon", "1 quai Perrache");
  await address(other.id, "Lyon", "1 quai Perrache");
  await address(other.id, "Paris", "2 rue de Rivoli");
  return { quai, other };
}

test("two accounts become one", async ({ page, company }) => {
  const admin = await company.admin();
  const { quai, other } = await two(admin);
  await page.setViewportSize({ width: 1400, height: 1000 });
  await admin.open(page, `comptes/${quai.id}`);
  await page.getByRole("button", { name: "Actions", exact: true }).first().click();
  await page.getByRole("menuitem", { name: "Fusionner avec…" }).click();
  await expect(page.getByRole("heading", { name: "Fusionner « Brasserie du Quai »" })).toBeVisible();
  await page.getByRole("searchbox").fill("quai");
  await page.getByRole("button", { name: "Le Quai", exact: true }).click();

  // What differs, with what is kept unless someone says otherwise.
  const take = (name: string) => page.getByRole("radio", { name, exact: true });
  await expect(take("Nom : Brasserie du Quai")).toBeChecked();
  await expect(take("Site web : vide")).not.toBeChecked();
  await expect(take("Site web : https://lequai.example")).toBeChecked();
  await take("Nom : Le Quai").check();
  // The name follows its record, whichever is kept.
  await take("Garder « Le Quai »").check();
  await expect(page.getByRole("heading", { name: "Ce qui rejoint « Le Quai »" })).toBeVisible();
  await expect(take("Nom : Le Quai")).toBeChecked();
  await take("Garder « Brasserie du Quai »").check();
  await expect(page.getByRole("heading", { name: "Ce qui rejoint « Brasserie du Quai »" })).toBeVisible();
  await page.getByRole("checkbox", { name: "Bar", exact: true }).uncheck();
  await expect(page.getByRole("checkbox", { name: "Bar", exact: true })).toBeEnabled();
  await expect(page.getByRole("checkbox", { name: "Bar", exact: true })).not.toBeChecked();
  const addresses = page.getByRole("row", { name: /^Adresses/ });
  await expect(addresses).toContainText("2 au total. 1 en double, à garder une seule fois.");
  await page.getByText(/autre champ est identique/).click();
  await expect(page.getByText("Prospect", { exact: true })).toBeVisible();
  await shot(page, "merge-1");
  // On a phone, nothing goes past the edge.
  await page.setViewportSize({ width: 390, height: 844 });
  const beyond = () => page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  await expect.poll(beyond).toBeLessThanOrEqual(0);
  await shot(page, "merge-phone");
  await page.setViewportSize({ width: 1400, height: 1000 });

  // Someone changes one of the two meanwhile.
  await page.getByRole("button", { name: "Continuer" }).click();
  const sure = page.getByRole("dialog", { name: "Fusionner « Le Quai » dans « Brasserie du Quai » ?" });
  await expect(sure).toContainText("Une fusion ne s'annule pas.");
  await expect(sure).toContainText("Changent de fiche : Adresses (1).");
  await shot(page, "merge-2");
  const { version } = await admin.api<{ version: number }>("GET", `/accounts/${other.id}`);
  await admin.api("PUT", `/accounts/${other.id}`, {
    version,
    account: { name: "Le Quai", status: "customer", website: "https://quai.example" },
  });
  await sure.getByRole("button", { name: "Fusionner", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("Vérifiez de nouveau.");
  await expect(take("Site web : https://quai.example")).toBeChecked();
  await page.getByRole("button", { name: "Continuer" }).click();
  await sure.getByRole("button", { name: "Fusionner", exact: true }).dblclick();

  await expect(page).toHaveURL(new RegExp(`comptes/${quai.id}$`));
  await expect(page.getByRole("heading", { name: "Le Quai", exact: true })).toBeVisible();
  await expect(page.getByText("Claire Morvan a fusionné cette fiche avec une autre")).toBeVisible();
  await expect(page.getByText("Nom : Brasserie du Quai → Le Quai")).toBeVisible();
  await expect(page.getByText("2 rue de Rivoli")).toBeVisible();
  await shot(page, "merge-3");

  // The other one leads there, and is only read.
  await page.getByRole("link", { name: /^L'autre fiche : Le Quai/ }).click();
  await expect(page).toHaveURL(new RegExp(`comptes/${other.id}$`));
  await expect(page.getByText("En lecture seule. Ne se restaure pas.")).toBeVisible();
  await expect(page.getByText("Fusionnée", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Restaurer" })).toHaveCount(0);
  await shot(page, "merge-4");
});

test("a list of duplicates leads to the merge, for who may do it", async ({ page, company }) => {
  const admin = await company.admin();
  const quai = await admin.account("Brasserie du Quai");
  const other = await admin.account("Brasserie des Quais");
  const rule = (fields: string[], name: string) =>
    admin.api("POST", "/schemas/tables/accounts/duplicate_rules", {
      key: name,
      labels: { fr: name },
      fields,
      loose: false,
      alike: { name: { level: "flexible", ignored: null } },
    });
  await rule(["name"], "near");
  await admin.open(page, "objets/account");
  await page.getByText("near", { exact: true }).first().click();
  await expect(page.getByText("1 ressemblance sur 2 fiches.")).toBeVisible();
  await page.getByText("1 ressemblance sur 2 fiches.").scrollIntoViewIfNeeded();
  await shot(page, "merge-6");
  await page.getByRole("link", { name: /^Fusionner « Brasserie d/ }).click();
  await expect(page.getByRole("radio", { name: "Garder « Brasserie des Quais »" })).toBeVisible();

  await shot(page, "merge-5");
  const paul = await company.member(admin, "Paul Gervais", ["accounts.read", "accounts.write"]);
  const context = await page.context().browser()!.newContext();
  const his = await context.newPage();
  await paul.open(his, `comptes/${quai.id}`);
  await expect(his.getByRole("link", { name: "Modifier" })).toBeVisible();
  await expect(his.getByRole("button", { name: "Actions", exact: true })).toHaveCount(0);
  await his.goto(`/${company.slug}/comptes/${quai.id}/fusionner?avec=${other.id}`);
  await expect(his).toHaveURL(new RegExp(`comptes/${quai.id}$`));
  await context.close();
});
