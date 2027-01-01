import { expect, nameIt, test } from "./company.ts";

test("a contact is created from an account, then linked to another one", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  await admin.account("Hôtel des Dunes");
  await admin.open(page, `comptes/${id}`);
  const section = page.locator("section", { has: page.getByRole("heading", { name: "Contacts" }) });
  await expect(section).toContainText("Aucun contact");

  await section.getByRole("button", { name: "Ajouter un contact" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("link", { name: "Créer un contact" }).click();
  await page.getByLabel("Prénom").fill("Awa");
  await page.getByLabel("Nom", { exact: true }).fill("Diallo");
  const email = page.getByLabel("E-mail", { exact: true });
  await page.getByRole("button", { name: "Ajouter un e-mail" }).click();
  // The first one stays empty: it is not sent.
  const second = page.getByLabel("E-mail 2", { exact: true });
  await expect(second).toBeFocused();
  await second.fill("awa");
  await page.getByLabel("Type, E-mail 2").selectOption("Personnel");
  await page.getByLabel("Téléphone", { exact: true }).fill("+33 (0)6 11 22 33 44");
  await page.getByLabel("Fonction").fill("Gérante");
  await page.getByRole("button", { name: "Créer le contact" }).click();
  await expect(second).toBeFocused();
  await expect(email).toHaveValue("");
  await second.fill("awa@example.test");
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
  await expect(section).toContainText("awa@example.test, Personnel");
  await expect(section).toContainText("+33 (0)6 11 22 33 44, Mobile");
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

  await page.getByRole("button", { name: "Modifier le lien : Hôtel des Dunes" }).click();
  await dialog.getByLabel("Fonction").fill("Associée");
  await dialog.getByRole("button", { name: "Enregistrer" }).click();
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
    await admin.api("POST", "/contacts", { contact: { last_name }, phones: [{ kind: "mobile", value: "01 02 03" }] });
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
  const contact = { last_name: "Diallo" };
  const { id } = await admin.api("POST", "/contacts", { contact });
  await admin.open(page, `contacts/${id}/modifier`);
  await page.getByLabel("Prénom").fill("Awa");
  await paul.api("PUT", `/contacts/${id}`, { version: 1, contact: { last_name: "Diallo-Petit" } });
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  const note = page.getByRole("alert");
  await expect(note).toContainText("Paul Gervais a modifié cette fiche pendant que vous écriviez");
  await expect(note).toContainText("Nom : Diallo → Diallo-Petit");
  await page.getByRole("button", { name: "Reprendre son changement" }).click();
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Awa Diallo-Petit" })).toBeVisible();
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

test("the e-mails and phones of a contact, with the types of the company", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  const { id } = await admin.api("POST", "/contacts", { contact: { last_name: "Diallo" } });
  await admin.open(page, "objets/contact");
  await page.getByRole("button", { name: "Types de téléphone, Liste de valeurs" }).click();
  const types = page.getByRole("region", { name: "Types de téléphone" });
  await expect(types.getByRole("listitem")).toHaveCount(3);
  await types.getByRole("button", { name: "Ajouter une valeur" }).click();
  await nameIt(page, "Standard", "Switchboard");
  await page.getByRole("button", { name: "Ajouter", exact: true }).click();
  await expect(page.getByText("« Standard » est ajoutée.")).toBeVisible();
  await page.getByRole("button", { name: "Fermer" }).click();
  await expect(types.getByRole("listitem")).toHaveCount(4);
  await page.getByRole("button", { name: "Types d'e-mail, Liste de valeurs" }).click();
  await expect(
    page.getByRole("region", { name: "Types d'e-mail" }).getByRole("listitem"),
  ).toHaveCount(3);

  await page.goto(`/${company.slug}/contacts/${id}`);
  const section = page.locator("section", {
    has: page.getByRole("heading", { name: "Coordonnées" }),
  });
  await expect(section).toContainText("Aucun e-mail ni téléphone");
  const dialog = page.getByRole("dialog");
  for (const number of ["01 02", "03 04"]) {
    await section.getByRole("button", { name: "Ajouter un téléphone" }).click();
    await dialog.getByLabel("Type").selectOption("Standard");
    await dialog.getByLabel("Téléphone").fill(number);
    await dialog.getByRole("button", { name: "Enregistrer" }).click();
    await expect(section.getByRole("link", { name: number })).toBeVisible();
  }
  await expect(page.getByText("03 04, Standard")).toBeVisible();

  // Twice the same is refused, next to the number.
  await section.getByRole("button", { name: "Modifier 03 04" }).click();
  await dialog.getByLabel("Téléphone").fill("01 02");
  await dialog.getByRole("button", { name: "Enregistrer" }).click();
  await expect(dialog).toContainText("Ce contact l'a déjà.");
  await dialog.getByLabel("Téléphone").fill("05 06");
  await dialog.getByLabel("Type").selectOption("Mobile");
  await dialog.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByText("03 04, Standard → 05 06, Mobile")).toBeVisible();
  // In the order of the types.
  await expect(section.getByRole("listitem").first()).toContainText("05 06");

  await section.getByRole("button", { name: "Retirer 01 02" }).click();
  await dialog.getByRole("button", { name: "Retirer" }).click();
  await expect(page.getByText("a retiré un téléphone")).toBeVisible();
  await expect(section.getByRole("listitem")).toHaveCount(1);

  const zoe = await company.member(admin, "Zoé Petit", ["contacts.read"]);
  const other = await page.context().browser()!.newPage();
  await zoe.open(other, `contacts/${id}`);
  await expect(other.getByRole("button", { name: "Modifier 05 06" })).toBeDisabled();
  await zoe.open(other, "objets/contact/tables/contacts.phone_types");
  await other.getByRole("button", { name: "Standard" }).click();
  await expect(other.getByRole("button", { name: "Enregistrer" })).toBeDisabled();
  await other.close();
});

test("the person in charge of a contact, as on an account", async ({ page, company }) => {
  const admin = await company.admin();
  const paul = await company.member(admin, "Paul Gervais", ["contacts.read"]);
  await admin.api("POST", "/contacts", { contact: { last_name: "Petit" } });
  await admin.open(page, "contacts/nouveau");
  await expect(page.getByRole("heading", { name: "Nouveau contact", exact: true })).toBeVisible();
  const owner = page.getByLabel("Responsable", { exact: true });
  await expect(owner).toHaveValue(admin.id);
  await expect(page.getByText("Vous, par défaut.")).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Diallo");
  await page.getByRole("button", { name: "Créer le contact" }).click();
  await expect(page.getByRole("heading", { name: "Diallo", exact: true })).toBeVisible();
  const card = page.locator("section", {
    has: page.getByRole("heading", { name: "Responsable", exact: true }),
  });
  await expect(card).toContainText("Claire Morvan");

  const edit = async (choice: string) => {
    await page.getByRole("link", { name: "Modifier", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Modifier le contact", exact: true })).toBeVisible();
    await owner.selectOption(choice);
    await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
    await expect(page.getByRole("heading", { name: "Diallo", exact: true })).toBeVisible();
  };
  await edit("Paul Gervais");
  await expect(card).toContainText("Paul Gervais");
  await expect(page.getByText("Responsable : Claire Morvan → Paul Gervais")).toBeVisible();

  // Found in the list, by the person.
  await page.goto(`/${company.slug}/contacts`);
  await expect(page.getByRole("heading", { name: "Contacts", exact: true })).toBeVisible();
  await expect(page.getByRole("row", { name: /Diallo/ })).toContainText("Paul Gervais");
  await expect(page.getByRole("row", { name: /Petit/ })).toContainText("Sans responsable");
  await owner.selectOption("Paul Gervais");
  await expect(page.getByText("1 contact", { exact: true })).toBeVisible();
  await expect(page).toHaveURL(new RegExp(`responsable=${paul.id}`));
  await page.getByRole("link", { name: "Diallo" }).click();
  await expect(page.getByRole("heading", { name: "Diallo", exact: true })).toBeVisible();
  await edit("Sans responsable");
  await expect(card).toContainText("Sans responsable");
  await expect(page.getByText("Responsable : Paul Gervais → vide")).toBeVisible();
});
