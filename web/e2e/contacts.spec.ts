import { expect, test } from "./company.ts";

test("a contact is created from an account, then linked to another one", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  await admin.account("Hôtel des Dunes");
  await admin.open(page, `comptes/${id}`);
  const section = page.locator("section", { has: page.getByRole("heading", { name: "Contacts" }) });
  await expect(section).toContainText("Aucun contact.");

  await section.getByRole("button", { name: "Ajouter un contact" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("link", { name: "Créer un contact" }).click();
  await page.getByLabel("Prénom").fill("Awa");
  await page.getByLabel("Nom", { exact: true }).fill("Diallo");
  await page.getByLabel("E-mail").fill("awa");
  await page.getByLabel("Mobile").fill("+33 (0)6 11 22 33 44");
  await page.getByLabel("Fonction").fill("Gérante");
  await page.getByRole("button", { name: "Créer le contact" }).click();
  await expect(page.getByLabel("E-mail")).toBeFocused();
  await page.getByLabel("E-mail").fill("awa@example.test");
  await page.getByRole("button", { name: "Créer le contact" }).click();

  // Back on the account, where the contact now is.
  await expect(page.getByRole("heading", { name: "Brasserie du Port" })).toBeVisible();
  await expect(section).toContainText("Gérante");
  await expect(section.getByRole("link", { name: "+33 (0)6 11 22 33 44" })).toHaveAttribute(
    "href",
    "tel:+33611223344",
  );
  await expect(section.getByRole("link", { name: "awa@example.test" })).toHaveAttribute(
    "href",
    "mailto:awa@example.test",
  );
  await section.getByRole("link", { name: "Awa Diallo" }).click();

  await page.getByRole("button", { name: "Ajouter un compte" }).click();
  await dialog.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(dialog).toContainText("Choisissez dans la liste.");
  await dialog.getByLabel("Rechercher un compte").fill("dunes");
  await expect(dialog.getByRole("button", { name: "Brasserie du Port" })).toBeHidden();
  await dialog.getByRole("button", { name: "Hôtel des Dunes" }).click();
  await dialog.getByLabel("Fonction").fill("Conseillère");
  await dialog.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(page.getByText("a ajouté un compte")).toBeVisible();
  await expect(page.getByText("Hôtel des Dunes, Conseillère")).toBeVisible();

  await page.getByRole("button", { name: "Modifier la fonction : Hôtel des Dunes" }).click();
  await dialog.getByLabel("Fonction").fill("Associée");
  await dialog.getByRole("button", { name: "Enregistrer la fonction" }).click();
  await expect(
    page.getByText("Hôtel des Dunes, Fonction : Conseillère → Associée"),
  ).toBeVisible();

  // The name of an account no longer linked is still told.
  await page.getByRole("button", { name: "Retirer Hôtel des Dunes" }).click();
  await dialog.getByRole("button", { name: "Retirer le lien" }).click();
  await expect(page.getByText("a retiré un compte")).toBeVisible();
  await expect(page.getByText("Hôtel des Dunes, Associée")).toBeVisible();
  await expect(page.getByRole("link", { name: "Hôtel des Dunes" })).toHaveCount(0);
});

test("an existing contact is found, added, then listed", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  for (const last_name of ["Diallo", "Petit"]) {
    await admin.api("POST", "/contacts", { contact: { last_name, phone: "01 02 03" } });
  }
  await admin.open(page, `comptes/${id}`);
  await page.getByRole("button", { name: "Ajouter un contact" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Petit" }).click();
  await dialog.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("Sans fonction")).toBeVisible();
  // Twice is refused, and said next to the choice.
  await page.getByRole("button", { name: "Ajouter un contact" }).click();
  await dialog.getByRole("button", { name: "Petit" }).click();
  await dialog.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(dialog).toContainText("Ce contact est déjà lié à ce compte.");
  await dialog.getByRole("button", { name: "Annuler" }).click();

  await admin.open(page, `contacts?compte=${id}`);
  await expect(page.getByText("1 contact")).toBeVisible();
  await page.getByRole("button", { name: "Voir tous les contacts" }).click();
  await expect(page.getByText("2 contacts")).toBeVisible();
  await page.getByRole("searchbox").fill("diallo");
  await expect(page.getByText("1 contact")).toBeVisible();
  await page.getByRole("link", { name: "Diallo" }).click();
  await page.getByRole("button", { name: "Archiver" }).click();
  await expect(page.getByText("Contact archivé.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Ajouter un compte" })).toBeHidden();
});

test("a contact changed by two people at once", async ({ page, company }) => {
  const admin = await company.admin();
  const paul = await company.member(admin, "Paul Gervais", ["contacts.read", "contacts.write"]);
  const contact = { last_name: "Diallo", phone: "01" };
  const { id } = await admin.api("POST", "/contacts", { contact });
  await admin.open(page, `contacts/${id}/modifier`);
  await page.getByLabel("Prénom").fill("Awa");
  await paul.api("PUT", `/contacts/${id}`, { version: 1, contact: { ...contact, phone: "02" } });
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  const note = page.getByRole("alert");
  await expect(note).toContainText("Paul Gervais a modifié cette fiche pendant que vous écriviez");
  await expect(note).toContainText("Téléphone : 01 → 02");
  await page.getByRole("button", { name: "Reprendre son changement" }).click();
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Awa Diallo" })).toBeVisible();
  await expect(page.locator(".facts").first()).toContainText("02");
});

test("contacts without the right to see accounts, and the other way round", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  const contact = await admin.api("POST", "/contacts", {
    contact: { last_name: "Diallo" },
    account: { account_id: id, job_title: "Gérante" },
  });
  const zoe = await company.member(admin, "Zoé Petit", ["contacts.read"]);
  await zoe.open(page, `contacts/${contact.id}`);
  await expect(page.getByRole("heading", { name: "Diallo" })).toBeVisible();
  await expect(page.getByText("a créé la fiche")).toBeVisible();
  await expect(page.getByRole("heading", { name: "Comptes" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Modifier" })).toBeDisabled();

  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  const other = await page.context().browser()!.newPage();
  await marc.open(other, `comptes/${id}`);
  await expect(other.getByRole("heading", { name: "Brasserie" })).toBeVisible();
  await expect(other.getByRole("heading", { name: "Adresses" })).toBeVisible();
  await expect(other.getByRole("heading", { name: "Contacts" })).toHaveCount(0);
  await other.close();
});
