import { addProperty, expect, test } from "./company.ts";

test("an administrator understands what happened", async ({ page, company }) => {
  const admin = await company.admin();
  await addProperty(admin, { key: "effectif", labels: { fr: "Effectif" }, type: "number" });
  const { id } = await admin.account("Brasserie Kerven");
  await admin.api("PUT", `/accounts/${id}`, {
    version: 1,
    account: { name: "Brasserie Kerven", status: "customer", extended: { effectif: 12 } },
  });
  const { id: contact } = await admin.api("POST", "/contacts", {
    contact: { first_name: "Anne", last_name: "Riou" },
    account: { account_id: id, job_title: "Directrice" },
  });
  // No block reacts to events yet: what one would do is made up.
  company.sql(`
    INSERT INTO kernel.events (actor, kind, version, entity_id, operation_id, tracking_id,
                               cause_id, root_id, root_actor, depth)
    SELECT 'system:sales', 'contact.updated', 1, '${contact}', gen_random_uuid(), 0,
           uid, uid, actor, 1
    FROM kernel.events WHERE kind = 'account.updated'`);
  await admin.open(page, "reglages");
  await page.getByRole("link", { name: "Évènements" }).click();

  const rows = page.getByRole("main").locator("ol > li");
  await expect(rows.first()).toContainText("Contact : Modification");
  await expect(rows.first()).toContainText("Le système");
  await expect(rows.first()).toContainText("À la suite d'une action de Claire Morvan");
  const updated = rows.filter({ hasText: "Compte : Modification" });
  await updated.getByRole("button", { name: "Voir le détail" }).click();
  await expect(updated.getByRole("row", { name: "Statut" })).toHaveText(/ProspectClient/);
  await expect(updated.getByRole("row", { name: "Effectif" })).toHaveText(/vide12/);
  await expect(updated).toContainText("accounts.accounts 1 ligne modifiée");
  await expect(updated.getByText("Traité")).toBeVisible();

  // From an effect to its cause.
  await updated.getByRole("link", { name: "Contact : Modification, Anne Riou" }).click();
  await expect(page.getByRole("heading", { name: "Contact : Modification" })).toBeVisible();
  await page.getByRole("link", { name: "Compte : Modification, Brasserie Kerven" }).click();
  await expect(page.getByRole("heading", { name: "Compte : Modification" })).toBeVisible();

  // To what happened before to the same record, up to the first time.
  await page
    .getByRole("link", { name: "Voir le précédent : Compte : Création, Brasserie Kerven" })
    .click();
  await expect(page.getByRole("heading", { name: "Compte : Création" })).toBeVisible();
  await expect(page.getByText("C'est le premier évènement connu de cette fiche.")).toBeVisible();
  await expect(page.getByRole("link", { name: /^Voir le précédent/ })).toHaveCount(0);
  await page.getByRole("link", { name: "Tous les évènements" }).click();

  // The filters stay in the address.
  await page.getByLabel("Objet").selectOption("Contact");
  await page.getByLabel("Auteur").selectOption("Claire Morvan");
  await expect(rows).toHaveCount(1);
  await page.reload();
  await expect(rows).toHaveCount(1);
  await expect(rows.last()).toContainText("Création");
  await page.getByLabel("Évènement", { exact: true }).selectOption("Archivage");
  await expect(page.getByRole("heading", { name: "Aucun évènement ne correspond" })).toBeVisible();
  await page.getByRole("button", { name: "Enlever les filtres" }).click();
  await expect(rows.first()).toBeVisible();
  await rows.filter({ hasText: "Contact : Création" }).getByRole("link").click();
  await expect(page.getByRole("heading", { name: "Anne Riou" })).toBeVisible();
});

test("an event of the company tells what it gave", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie Kerven");
  // Nothing sends one yet: what a button would do is made up.
  const sent = {
    labels: { fr: "Installation demandée" },
    module: { key: "installation", labels: { fr: "Installation" } },
    sent_by: { key: "sales", labels: { fr: "Ventes" } },
    fields: [
      { key: "wished_date", labels: { fr: "Date souhaitée" }, type: "date", chosen: [] },
      { key: "urgency", labels: { fr: "Urgence" }, type: "list", chosen: [{ fr: "Forte" }] },
      { key: "note", labels: { fr: "Remarque" }, type: "text", chosen: [] },
    ],
    values: { wished_date: "2027-02-01", urgency: "high" },
  };
  company.sql(`
    INSERT INTO kernel.events (actor, kind, version, entity_id, entity_type, payload,
                               operation_id, tracking_id, root_id, depth)
    SELECT actor, 'event.installation_requested', 1, about.id, about.object,
           '${JSON.stringify(sent)}', gen_random_uuid(), 0, uid, 0
    FROM kernel.events,
         (VALUES ('${id}'::uuid, 'account'), (NULL, NULL)) about (id, object)
    WHERE kind = 'account.created' ORDER BY about.id NULLS LAST`);
  await admin.open(page, "reglages/evenements");
  const rows = page.getByRole("main").locator("ol > li");
  // The last one is about no record, so nothing opens from it.
  await expect(rows.first()).toContainText("Installation demandée");
  await expect(rows.first()).not.toContainText("Brasserie Kerven");
  await expect(rows.nth(1).getByRole("link", { name: "Brasserie Kerven" })).toBeVisible();
  await rows.nth(1).getByRole("button", { name: "Voir le détail" }).click();
  await expect(rows.nth(1).getByRole("row", { name: "Date souhaitée" })).toContainText("2027");
  await expect(rows.nth(1).getByRole("row", { name: "Urgence" })).toContainText("Forte");
  await expect(rows.nth(1).getByRole("row", { name: "Remarque" })).toContainText("vide");
  await expect(rows.nth(1).getByRole("row", { name: "Apporté par" })).toContainText("Installation");
  await expect(rows.nth(1).getByRole("row", { name: "Utilisé par" })).toContainText("Ventes");

  // On the record too.
  await rows.nth(1).getByRole("link", { name: "Brasserie Kerven", exact: true }).click();
  await expect(page.getByText(/a déclenché «\sInstallation demandée\s»/)).toBeVisible();
});

test("what can happen leads to what happened", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.account("Brasserie Kerven");
  await admin.open(page, "reglages/evenements/possibles");
  const account = page.getByRole("region", { name: "Compte", exact: true });
  await expect(account).toContainText("account.updated");
  await expect(account.getByRole("listitem").filter({ hasText: "Archivage" })).toContainText("Aucun");
  await expect(account).toContainText("Chaque évènement donne : Nom, Statut");
  await page.getByLabel("Objet ou évènement").fill("introuvable");
  await expect(page.getByText("Aucun objet ni évènement ne porte ce nom.")).toBeVisible();
  await page.getByLabel("Objet ou évènement").fill("creation");
  await expect(account.getByRole("listitem")).toHaveCount(1);

  // A click anywhere on the line shows what the event holds.
  await account.getByText("account.created", { exact: true }).click({ force: true });
  const line = account.getByRole("listitem");
  await expect(line.getByRole("row", { name: "Statut state.status" })).toBeVisible();
  await expect(line.locator("pre")).toContainText('"name": "Brasserie Kerven"');
  await expect(line.getByRole("link", { name: "Voir dans le journal" })).toBeVisible();
  await line.getByRole("button", { name: "Voir le détail : Création" }).click();
  await expect(line.locator("pre")).toHaveCount(0);
  await page.getByLabel("Objet ou évènement").fill("account.archived");
  await account.getByText("account.archived", { exact: true }).click({ force: true });
  await expect(line).toContainText("aucun exemple à montrer");
  await page.getByLabel("Objet ou évènement").fill("creation");
  await account.getByRole("link", { name: "1 ces 30 jours" }).click();
  await expect(page.getByLabel("Période")).toHaveValue("30");
  await expect(page.getByRole("link", { name: "Brasserie Kerven" })).toBeVisible();
});

test("the events are only for administrators", async ({ page, company }) => {
  const admin = await company.admin();
  const paul = await company.member(admin, "Paul Renaud", ["accounts.read"]);
  await paul.open(page, "reglages/evenements");
  await expect(page.getByRole("heading", { name: "Réglages" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Évènements" })).toHaveCount(0);
  await expect(page.getByLabel("Période")).toHaveCount(0);
});
