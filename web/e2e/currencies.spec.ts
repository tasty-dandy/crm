import { expect, test } from "./company.ts";

test("the company chooses the currencies that it works in", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "reglages");
  const card = page.getByRole("region", { name: "Devises acceptées" });
  const line = (name: string) => card.getByRole("row").filter({ hasText: name });
  await expect(line("Euro EUR")).toContainText("Référence");

  // By its country.
  await card.getByRole("button", { name: "Accepter une devise" }).click();
  const dialog = page.getByRole("dialog", { name: "Accepter une devise" });
  await expect(dialog.getByRole("listitem").filter({ hasText: "EUR" })).toContainText("Déjà acceptée");
  const search = dialog.getByLabel("Nom, code ou pays");
  await search.fill("rien de tel");
  await expect(dialog.getByText("Aucune devise ne correspond.")).toBeVisible();
  await search.fill("Liechtenstein");
  await dialog.getByRole("button", { name: "Accepter : franc suisse" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(card.getByText("Devise acceptée : franc suisse.")).toBeVisible();

  await card.getByRole("button", { name: "Mettre en référence : Franc suisse" }).click();
  await expect(line("Franc suisse CHF")).toContainText("Référence");
  await expect(line("Franc suisse CHF").getByRole("button")).toHaveCount(0);
  await card.getByRole("button", { name: "Retirer : Euro" }).click();
  await expect(line("Euro EUR")).toHaveCount(0);

  // That of a new country is only proposed.
  await page.getByLabel("Pays de référence", { exact: true }).selectOption("Japon");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).first().click();
  await expect(card.getByText("Pays de référence : Japon.")).toBeVisible();
  await expect(line("Yen")).toHaveCount(0);
  await card.getByRole("button", { name: "Accepter : yen" }).click();
  await expect(line("Yen")).toBeVisible();
  await expect(card.getByText("Pays de référence : Japon.")).toHaveCount(0);
});

test("a member reads them without changing them", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.api("POST", "/tenant/currencies", { code: "CHF" });
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  await marc.open(page, "reglages");
  const card = page.getByRole("region", { name: "Devises acceptées" });
  await expect(card.getByText("Franc suisse")).toBeVisible();
  await expect(card.getByRole("button", { name: "Accepter une devise" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
});
