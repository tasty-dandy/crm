import type { Locator } from "@playwright/test";
import { expect, test } from "./company.ts";

/** In the padding of the line, below what it shows. */
async function clickBeside(line: Locator) {
  const { width, height } = (await line.boundingBox())!;
  await line.click({ position: { x: width / 2, y: height - 4 } });
}

test("a line opens wherever it is clicked", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  const address = { kind: "billing", line1: "3 quai des Brasseurs", city: "Nantes", country: "FR" };
  await admin.api("POST", `/accounts/${id}/addresses`, address);
  const contact = await admin.api("POST", "/contacts", {
    contact: { last_name: "Diallo" },
    account: { account_id: id, job_title: "Gérante" },
  });
  const reach = { kind: "work", value: "awa@example.test" };
  await admin.api("POST", `/contacts/${contact.id}/emails`, reach);
  const dialog = page.getByRole("dialog");
  const line = (text: string) => page.getByRole("listitem").filter({ hasText: text }).first();

  await admin.open(page, "comptes");
  await clickBeside(page.getByRole("row").filter({ hasText: "Brasserie" }));
  await expect(page).toHaveURL(new RegExp(`/comptes/${id}$`));

  // A window, for what has no page.
  await clickBeside(line("3 quai des Brasseurs"));
  await expect(dialog.getByLabel("Ville")).toHaveValue("Nantes");
  await dialog.getByRole("button", { name: "Annuler" }).click();
  // Its own buttons do only what they tell.
  await line("3 quai des Brasseurs").getByRole("button", { name: /^Retirer/ }).click();
  await expect(dialog.getByRole("button", { name: "Retirer l'adresse" })).toBeVisible();
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await line("Diallo").getByRole("button", { name: /^Modifier la fonction/ }).click();
  await expect(dialog.getByLabel("Fonction")).toHaveValue("Gérante");
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await expect(page).toHaveURL(new RegExp(`/comptes/${id}$`));

  // With the keyboard.
  await line("Diallo").getByRole("link", { name: "Diallo" }).focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(new RegExp(`/contacts/${contact.id}$`));
  // The page before shows this address too, and stays a moment after the URL changed.
  await expect(page.getByRole("heading", { name: "Diallo", level: 1 })).toBeVisible();
  await clickBeside(line("awa@example.test"));
  await expect(dialog.getByLabel("E-mail")).toHaveValue("awa@example.test");
  await dialog.getByRole("button", { name: "Annuler" }).click();

  await page.setViewportSize({ width: 390, height: 844 });
  for (const path of ["comptes", `comptes/${id}`, "contacts", `contacts/${contact.id}`]) {
    await page.goto(`/${company.slug}/${path}`);
    await expect(page.locator(".opens").first()).toBeVisible();
    const over = () => page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    expect(await over(), path).toBeLessThanOrEqual(0);
  }
});

test("a line that may not be opened stays closed", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  const address = { kind: "billing", line1: "3 quai des Brasseurs", city: "Nantes", country: "FR" };
  await admin.api("POST", `/accounts/${id}/addresses`, address);
  const zoe = await company.member(admin, "Zoé Petit", ["accounts.read"]);
  await zoe.open(page, `comptes/${id}`);
  const name = page.getByRole("button", { name: "3 quai des Brasseurs", exact: true });
  await expect(name).toBeDisabled();
  await expect(name).toHaveAccessibleDescription(/demandez l'accès/);
  await clickBeside(page.getByRole("listitem").filter({ has: name }));
  await expect(page.getByRole("dialog")).toHaveCount(0);
});
