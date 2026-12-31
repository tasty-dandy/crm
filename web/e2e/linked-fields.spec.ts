import { expect, nameIt, test } from "./company.ts";

/** Adds a field to a table linked to an object. */
async function add(
  admin: { api<T>(method: string, path: string, data?: unknown): Promise<T> },
  table: string,
  field: { key: string; labels: { fr: string }; required?: boolean },
) {
  const { id } = await admin.api<{ id: string }>("PUT", `/schemas/tables/${table}`);
  await admin.api("POST", `/schemas/${id}/fields`, { type: "text", ...field });
}

const ADDRESS = { kind: "billing", line1: "12 quai des Brumes", city: "Brest", country: "FR" };
const HOURS = { key: "delivery_hours", labels: { fr: "Horaires de livraison" } };

test("adding a field to the addresses, archived once it is used", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const grid = page.locator(".pg");
  await diagram.getByRole("button", { name: "Adresses, Table liée", exact: true }).click();
  await expect(grid.getByRole("heading", { name: "Adresses", exact: true })).toBeVisible();
  await grid.getByRole("button", { name: "Ajouter un champ", exact: true }).click();
  await nameIt(page, "Horaires de livraison", "Delivery hours");
  await expect(grid.getByText("delivery_hours", { exact: true })).toBeVisible();
  await grid.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(grid.getByText("Le champ « Horaires de livraison » est créé.")).toBeVisible();
  const drawn = diagram
    .getByRole("group", { name: "Adresses, Table liée", exact: true })
    .getByRole("button", { name: "Horaires de livraison Texte", exact: true });
  await expect(drawn).toHaveAttribute("aria-pressed", "true");
  // It counts addresses, and nobody uses it yet.
  await expect(grid.getByText("0 adresse", { exact: true })).toBeVisible();
  await expect(grid.getByRole("button", { name: "Supprimer", exact: true })).toBeVisible();

  const extended = { delivery_hours: "8 h" };
  await admin.api("POST", `/accounts/${id}/addresses`, { ...ADDRESS, extended });
  await page.reload();
  await expect(grid.getByText("1 adresse", { exact: true })).toBeVisible();
  await expect(grid.getByRole("button", { name: "Supprimer", exact: true })).toHaveCount(0);
  await grid.getByRole("button", { name: "Archiver", exact: true }).click();
  await expect(grid.getByText("Champ archivé", { exact: false })).toBeVisible();
  await grid.getByRole("button", { name: "Restaurer", exact: true }).click();
  await expect(drawn).toBeVisible();
});

test("filling a field added to the addresses", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  await admin.api("POST", `/accounts/${id}/addresses`, ADDRESS);
  await add(admin, "accounts.addresses", HOURS);
  await admin.open(page, `comptes/${id}`);
  await expect(page.getByRole("heading", { name: "Brasserie du Port", exact: true })).toBeVisible();
  const card = page.locator("section", {
    has: page.getByRole("heading", { name: "Adresses", exact: true }),
  });
  await expect(card.getByText("12 quai des Brumes", { exact: true })).toBeVisible();
  // Nothing for what is empty.
  await expect(card.getByText("Horaires de livraison")).toHaveCount(0);
  const dialog = page.getByRole("dialog");
  const fill = async (value: string) => {
    await card.getByRole("button", { name: "12 quai des Brumes", exact: true }).click();
    await expect(dialog.getByRole("heading", { name: "Champs de Norélia", exact: true })).toBeVisible();
    await dialog.getByLabel("Horaires de livraison").fill(value);
    await dialog.getByRole("button", { name: "Enregistrer l'adresse", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect(card.getByText(value, { exact: true })).toBeVisible();
  };
  await fill("8 h – 12 h");
  await fill("7 h – 11 h");
  await expect(page.getByText("Horaires de livraison : 8 h – 12 h → 7 h – 11 h")).toBeVisible();
});

test("adding a field to the link between a contact and an account", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  const contact = await admin.api("POST", "/contacts", {
    contact: { first_name: "Claire", last_name: "Petit" },
    account: { account_id: id, job_title: "Gérante" },
  });
  await admin.open(page, "objets/contact");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Contact" });
  const grid = page.locator(".pg");
  const link = diagram.getByRole("button", { name: "Contacts → Comptes", exact: true });
  await link.focus();
  await page.keyboard.press("Enter");
  await expect(grid.getByRole("heading", { name: "Contacts → Comptes", exact: true })).toBeVisible();
  await grid.getByRole("button", { name: "Ajouter un champ", exact: true }).click();
  await nameIt(page, "Arrivée", "Since");
  await grid.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(grid.getByText("Le champ « Arrivée » est créé.")).toBeVisible();
  // Drawn with what the contact does there.
  const drawn = diagram
    .getByRole("group", { name: "Contacts, Objet", exact: true })
    .getByRole("button", { name: "Arrivée Texte", exact: true });
  await expect(drawn).toHaveAttribute("aria-pressed", "true");
  await expect(grid.getByText("0 lien avec un compte", { exact: true })).toBeVisible();
  await grid.getByRole("button", { name: "Liens avec un compte", exact: true }).click();
  await expect(link).toHaveAttribute("aria-pressed", "true");
  await expect(grid.getByRole("button", { name: "Arrivée" })).toBeVisible();

  await page.goto(`/${company.slug}/contacts/${contact.id}`);
  await expect(page.getByRole("heading", { name: "Claire Petit", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Modifier le lien : Brasserie du Port", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Arrivée").fill("Mai 2024");
  await dialog.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("a modifié le lien avec un compte")).toBeVisible();
  await expect(page.getByText("Arrivée : vide → Mai 2024", { exact: true })).toBeVisible();
  // The other side of the link shows it too.
  await page.getByRole("link", { name: "Brasserie du Port", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Port", exact: true })).toBeVisible();
  await expect(page.getByText("Mai 2024", { exact: true })).toBeVisible();
});

test("a new contact is only asked what is required", async ({ page, company }) => {
  const admin = await company.admin();
  await add(admin, "contacts.phones", { key: "call", labels: { fr: "À appeler" }, required: true });
  await add(admin, "contacts.phones", { key: "note", labels: { fr: "Remarque" } });
  await add(admin, "contacts.emails", { key: "team", labels: { fr: "Équipe" } });
  await admin.open(page, "contacts/nouveau");
  await page.getByLabel("Nom", { exact: true }).fill("Petit");
  const call = page.getByLabel("À appeler", { exact: true });
  // An empty line asks nothing.
  await expect(page.getByLabel("Téléphone", { exact: true })).toBeVisible();
  await expect(call).toHaveCount(0);
  await page.getByLabel("Téléphone", { exact: true }).fill("0611223344");
  await expect(call).toBeVisible();
  await expect(page.getByLabel(/^Remarque/)).toHaveCount(0);
  await page.getByLabel("E-mail", { exact: true }).fill("claire@example.test");
  await expect(page.getByLabel(/^Équipe/)).toHaveCount(0);
  await page.getByRole("button", { name: "Créer le contact", exact: true }).click();
  await expect(call).toHaveAttribute("aria-invalid", "true");
  await expect(call).toBeFocused();
  await expect(page.getByText("À remplir.", { exact: true })).toBeVisible();
  await call.fill("Après 14 h");
  await page.getByRole("button", { name: "Créer le contact", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Petit", exact: true })).toBeVisible();
  await expect(page.getByText("Après 14 h", { exact: true })).toBeVisible();

  // The same refusal afterwards, and the others can be filled.
  await page.getByRole("button", { name: "Modifier 0611223344", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("À appeler").fill("");
  await dialog.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(dialog.getByText("À remplir.", { exact: true })).toBeVisible();
  await dialog.getByLabel("À appeler").fill("Le matin");
  await dialog.getByLabel("Remarque").fill("Demander Zoé");
  await dialog.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText("À appeler : Après 14 h → Le matin", { exact: true })).toBeVisible();
  await expect(page.getByText("Demander Zoé", { exact: true })).toBeVisible();
});
