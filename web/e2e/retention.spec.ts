/** Nobody is kept for ever. */
import { expect, test } from "./company.ts";

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ deviceScaleFactor: folder ? 2 : 1 });

/** As if nothing had happened about them for this long. */
const older = (time: string, name: string) => `
  ALTER TABLE contacts.contacts DISABLE TRIGGER USER;
  UPDATE contacts.contacts SET updated_at = now() - interval '${time}' WHERE last_name = '${name}';
  ALTER TABLE contacts.contacts ENABLE TRIGGER USER;
  ALTER TABLE kernel.events DISABLE TRIGGER USER;
  UPDATE kernel.events SET occurred_at = now() - interval '${time}'
    WHERE entity_id IN (SELECT id FROM contacts.contacts WHERE last_name = '${name}');
  ALTER TABLE kernel.events ENABLE TRIGGER USER;`;

test("a company chooses how long a contact without activity stays", async ({ page, company }) => {
  const admin = await company.admin();
  const shot = async (name: string) => {
    if (folder) await page.screenshot({ path: `${folder}/retention-${name}.png`, fullPage: true });
  };
  const over = () =>
    page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  const account = await admin.account("Brasserie du Port");
  const made: Record<string, string> = {};
  for (const [first_name, last_name, years] of [
    ["Julie", "Lambert", "3 years"],
    ["Karim", "Benali", "3 years"],
    ["Anne", "Morel", "2 years"],
    ["Paul", "Morvan", "1 day"],
  ] as const) {
    const { id } = await admin.api("POST", "/contacts", {
      contact: { first_name, last_name },
      ...(last_name === "Lambert" && { account: { account_id: account.id } }),
    });
    made[last_name] = id;
    company.sql(older(years, last_name));
  }

  await admin.open(page, "reglages");
  await page.getByRole("link", { name: "Données personnelles" }).click();
  const main = page.getByRole("main");
  const after = page.getByLabel("Anonymiser un contact après");
  await expect(after).toHaveValue("3");
  await expect(main).toContainText("2 contacts. Sans rien faire, ils le seront à la date indiquée.");
  await expect(main).toContainText(/Brasserie du Port\. Dernière activité le .+\. Anonymisation le .+\./);
  await expect(main).toContainText("Sans compte.");
  await shot("1-page");

  // Shorter: who goes with it is told before it is saved.
  await after.selectOption("2 ans sans activité");
  await expect(main).toContainText("Avec 2 ans, 1 contact sera anonymisé dans 30 jours.");
  await shot("2-shorter");
  await page.getByRole("button", { name: "Voir le contact" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Anne Morel");
  await expect(dialog.getByRole("button", { name: /Garder/ })).toHaveCount(0);
  await shot("3-added");
  await dialog.getByRole("button", { name: "Fermer" }).click();
  await page.getByRole("button", { name: "Annuler" }).click();
  await expect(after).toHaveValue("3");
  await after.selectOption("2 ans sans activité");
  await page.getByRole("button", { name: "Passer à 2 ans" }).click();
  await expect(main).toContainText("3 contacts. Sans rien faire");
  await page.reload();
  await expect(after).toHaveValue("2");

  await page.getByRole("button", { name: "Garder 2 ans de plus : Julie Lambert" }).click();
  await expect(main).toContainText("2 contacts. Sans rien faire");
  await expect(main).not.toContainText("Julie Lambert");
  await page.setViewportSize({ width: 375, height: 800 });
  expect(await over()).toBe(0);
  await shot("4-phone");
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole("button", { name: "Tout garder" }).click();
  await expect(main).toContainText("Personne. Un contact apparaît ici 30 jours avant.");

  await admin.open(page, `contacts/${made["Lambert"]}`);
  await expect(main).toContainText("a gardé le contact plus longtemps");
});
