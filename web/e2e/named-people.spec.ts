import type { Page } from "@playwright/test";
import { expect, nameIt, type Person, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("a field names people, who see the record", async ({ page, browser, company }) => {
  test.setTimeout(150_000);
  const claire = await company.admin();
  const role = await claire.api("POST", "/roles", {
    name: "Ventes",
    permissions: ["accounts.read", "accounts.write"],
    scopes: { "accounts.read": "own" },
  });
  const sales = await claire.api("POST", "/teams", { name: "Ventes" });
  const support = await claire.api("POST", "/teams", { name: "Support" });
  const profile = await claire.api("POST", "/profiles", {
    name: "Commercial",
    role_id: role.id,
    team_id: sales.id,
  });
  const join = async (name: string, email: string): Promise<Person> => {
    const input = { email: `${email}-${company.slug}@norelia.test`, profile_id: profile.id };
    const invited = await claire.api<{ token: string }>("POST", "/users/invitations", input);
    return company.join(invited.token, name, input.email);
  };
  const hugo = await join("Hugo Petit", "hugo");
  await join("Léa Martin", "lea");
  const { id } = await claire.api("PUT", "/schemas/tables/accounts");
  const team = { key: "team", labels: { fr: "Suivi par" }, type: "link", target: "team" };
  await claire.api("POST", `/schemas/${id}/fields`, { ...team, multiple: false, required: false });

  // The field, in the grid.
  await claire.open(page, "objets/account/tables/accounts.accounts/nouveau-champ");
  const grid = page.locator(".pg");
  await expect(grid).toBeVisible(SLOW);
  await nameIt(page, "Commerciaux", "Salespeople");
  await grid.getByLabel("Type", { exact: true }).selectOption({ label: "Lien vers un objet" });
  await grid.getByLabel("Vers", { exact: true }).selectOption({ label: "Membre de l'entreprise" });
  await shot(page, "people-field");
  await grid.getByLabel("Plusieurs", { exact: true }).selectOption({ label: "Oui" });
  await grid.getByLabel("Parmi", { exact: true }).selectOption({ label: "Ventes" });
  await expect(grid.getByLabel("Ces personnes voient la fiche")).toHaveValue("false");
  await page.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(page).toHaveURL(/\/champs\//, SLOW);
  await expect(grid.getByLabel("Parmi", { exact: true })).toHaveValue(sales.id);
  await shot(page, "people-field-made");
  const fieldPage = page.url();

  // On a record: only the people of the team, and what being chosen does not do.
  const account = await claire.account("Café Élan");
  await claire.account("Boulangerie Morel");
  await claire.open(page, `comptes/${account.id}/modifier`);
  const people = page.getByRole("group", { name: /^Commerciaux/ });
  await expect(people).toContainText("Seulement les personnes de l'équipe « Ventes ».", SLOW);
  await expect(people).toContainText("ne donne pas accès à la fiche");
  await people.getByRole("button", { name: "Ajouter : Commerciaux" }).click();
  await expect(people.getByRole("listitem")).toHaveText([/Hugo Petit/, /Léa Martin/]);
  await shot(page, "people-search");
  await people.getByRole("searchbox", { name: "Chercher un nom" }).fill("hug");
  await expect(people.getByRole("listitem")).toHaveCount(1);
  await people.getByRole("button", { name: /Hugo Petit/ }).click();
  await people.getByRole("button", { name: "Ajouter : Commerciaux" }).click();
  await people.getByRole("button", { name: /^LM|^Léa Martin/ }).click();
  await expect(people.getByRole("listitem")).toHaveText([/Hugo Petit/, /Léa Martin/]);
  await shot(page, "people-chosen");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  const fact = page.getByRole("definition").filter({ hasText: "Hugo Petit" });
  await expect(fact).toContainText("Léa Martin", SLOW);
  await shot(page, "people-record");

  // Hugo only sees his own: this one opens once the field says so.
  const other = await browser.newPage();
  await hugo.open(other, "comptes");
  await expect(other.getByRole("heading", { name: "Comptes" })).toBeVisible(SLOW);
  await expect(other.getByText("Café Élan")).toHaveCount(0);
  await page.goto(fieldPage);
  const opens = grid.getByLabel("Ces personnes voient la fiche");
  await opens.selectOption({ label: "Oui" });
  const known = grid.getByLabel("Fiches qui s'ouvrent aux personnes désignées : 1");
  await expect(known).toBeVisible();
  await shot(page, "people-opening");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Enregistré")).toHaveCount(0);
  await known.check();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Enregistré")).toBeVisible(SLOW);
  await other.reload();
  await expect(other.getByRole("link", { name: "Café Élan" })).toBeVisible(SLOW);
  const filter = other.getByRole("combobox", { name: "Commerciaux" });
  await filter.selectOption({ label: "moi" });
  await expect(other).toHaveURL(/extended\.\w+=me/);
  await expect(other.getByText("1 compte", { exact: true })).toBeVisible();
  await shot(other, "people-list");
  await other.close();

  // A preset puts who uses it.
  await claire.open(page, "objets/presets/nouveau");
  await page.getByLabel("Nom du preset").fill("Le mien");
  await page.getByLabel("S'applique à").selectOption("Compte");
  await page.getByRole("button", { name: "Créer le preset" }).click();
  await page.getByLabel("Ajouter un champ").selectOption("Commerciaux");
  const filled = page.getByRole("group", { name: "Commerciaux" });
  // Nobody is the same in every environment: only a copy.
  await expect(filled.getByLabel("Remplissage").getByRole("option")).toHaveText([
    "Copie depuis une source",
  ]);
  await filled.getByLabel("Source").selectOption({ label: "Personne connectée › Moi" });
  await shot(page, "people-preset");
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(page.getByRole("listitem").filter({ hasText: "Commerciaux" })).toContainText("Moi", SLOW);

  // Whoever leaves is replaced, field by field.
  await claire.account("Scierie", { assigned_user_id: hugo.id });
  await claire.open(page, "reglages/membres");
  await page.getByRole("button", { name: "Hugo Petit" }).click();
  await page.getByRole("button", { name: "Couper l'accès…" }).click();
  const dialog = page.getByRole("dialog", { name: "Couper l'accès de Hugo Petit ?" });
  await expect(dialog.getByRole("row", { name: /^Responsable/ })).toContainText("1 compte");
  await expect(dialog.getByRole("row", { name: /^Dans « Commerciaux »/ })).toContainText("1 compte");
  await dialog
    .getByLabel("Qui reprend : Dans « Commerciaux »")
    .selectOption({ label: "Personne" });
  await shot(page, "people-departure");
  await dialog.getByRole("button", { name: "Couper l'accès" }).click();
  await expect(dialog).toHaveCount(0, SLOW);
  await claire.open(page, `comptes/${account.id}`);
  await expect(page.getByRole("definition").filter({ hasText: "Léa Martin" })).not.toContainText("Hugo");

  // A team that records have is replaced too.
  type Whole = { version: number; name: string; status: string; extended: object };
  const now = await claire.api<Whole>("GET", `/accounts/${account.id}`);
  const fields = { ...now.extended, team: support.id };
  await claire.api("PUT", `/accounts/${account.id}`, {
    version: now.version,
    account: { name: now.name, status: now.status, extended: fields },
  });
  await claire.open(page, `reglages/equipes/${support.id}`);
  await page.getByRole("button", { name: "Supprimer l'équipe…" }).click();
  const deleting = page.getByRole("dialog");
  await expect(deleting).toContainText("Cette équipe est choisie sur 1 compte.", SLOW);
  await deleting.getByLabel("Équipe qui la remplace").selectOption({ label: "Ventes" });
  await shot(page, "people-team");
  await deleting.getByRole("button", { name: "Supprimer l'équipe" }).click();
  await expect(deleting).toHaveCount(0, SLOW);
  await claire.open(page, `comptes/${account.id}`);
  await expect(page.getByRole("definition").filter({ hasText: "Ventes" })).toBeVisible(SLOW);

  // The team that a field is limited to stays.
  await claire.open(page, `reglages/equipes/${sales.id}`);
  await page.getByRole("button", { name: "Supprimer l'équipe…" }).click();
  await deleting.getByRole("button", { name: "Supprimer l'équipe" }).click();
  await expect(deleting).toContainText("Des réglages l'utilisent : « Commerciaux »", SLOW);
  await shot(page, "people-team-kept");
});
