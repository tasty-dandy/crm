import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const FEED = "reglages/donnees-rapports";

const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

test("an administrator chooses what reports read", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  await admin.open(page, FEED);
  await expect(page.getByText("Rien n'est exposé pour l'instant.")).toBeVisible();
  await page.getByLabel("Contacts", { exact: true }).check();
  await page.getByRole("button", { name: "Colonnes de « Contacts »" }).click();
  const identifier = page.getByLabel("Identifiant toujours").first();
  await expect(identifier).toBeChecked();
  await expect(identifier).toBeDisabled();
  // Who someone is waits for a choice.
  const name = page.getByRole("checkbox", { name: /^Nom RGPD/ });
  await expect(name).not.toBeChecked();
  await name.check();
  const told = page.getByText("1 colonne « RGPD » va sortir");
  await expect(told).toBeVisible();
  await shot(page, "feed-choosing");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByText("1 colonne « RGPD » sort", { exact: true })).toBeVisible();

  // Nothing is lost by mistake.
  await page.getByLabel("Contacts", { exact: true }).uncheck();
  await page.getByRole("button", { name: "Annuler", exact: true }).click();
  await page.getByRole("button", { name: "Continuer" }).click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const losing = page.getByRole("dialog", { name: "Ne plus exposer ces données ?" });
  await expect(losing.getByText("Contacts")).toBeVisible();
  await losing.getByRole("button", { name: "Annuler" }).click();
  await page.getByRole("button", { name: "Annuler", exact: true }).click();
  await page.getByRole("button", { name: "Annuler les changements" }).click();
  await expect(page.getByLabel("Contacts", { exact: true })).toBeChecked();

  // A key that reads them lasts a year at most.
  const profile = { name: "Rapports", permissions: ["feed.read", "contacts.read"] };
  await admin.api("POST", "/access-profiles", profile);
  await page.getByRole("link", { name: "Créer une clé d'API" }).click();
  await page.getByLabel("Nom", { exact: true }).fill("Rapports des ventes");
  await page.getByLabel("Profil d'accès").selectOption("Rapports");
  await expect(page.getByText("la clé dure un an au plus")).toBeVisible();
  await page.getByLabel("Fin", { exact: true }).selectOption("Sans fin");
  await page.getByRole("button", { name: "Créer la clé" }).click();
  await expect(page.getByText(/dure un an au plus\s: choisissez une fin/)).toBeVisible();
  await page.getByLabel("Fin", { exact: true }).selectOption("Dans 90 jours");
  await page.getByRole("button", { name: "Créer la clé" }).click();
  await page.getByRole("button", { name: "J'ai copié la clé" }).click();
  await admin.open(page, FEED);
  await expect(page.getByRole("link", { name: "Rapports des ventes" })).toBeVisible();
  await shot(page, "feed-readers");

  // What was read stays elsewhere once someone is anonymised.
  const contact = { contact: { first_name: "Awa", last_name: "Diallo" }, emails: [] };
  const made = await admin.api("POST", "/contacts", contact);
  await admin.open(page, `contacts/${made.id}`);
  await page.getByRole("button", { name: "Actions" }).click();
  await page.getByRole("menuitem", { name: /Anonymiser/ }).click();
  await expect(page.getByText("Des copies peuvent rester ailleurs.")).toBeVisible();
  await shot(page, "feed-anonymising");
});

test("an administrator prepares a view", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  const group = await admin.api("POST", "/accounts", { name: "Groupe Rivages", status: "prospect" });
  for (const name of ["Cabinet Morel", "Studio Lanterne"]) {
    await admin.api("POST", "/accounts", { name, status: "customer", parent_id: group.id });
  }
  const condition = { type: "field", field: "status", is: "is", value: "customer" };
  const definition = { matching: "all", conditions: [condition] };
  const mine = { type: "field", field: "assigned_user_id", is: "me" };
  for (const [name, one] of [["Clients", condition], ["À moi", mine]] as const) {
    const guard = { object: "account", labels: { fr: name }, definition };
    await admin.api("POST", "/guards", { ...guard, definition: { ...definition, conditions: [one] } });
  }
  await admin.open(page, FEED);
  await page.getByRole("link", { name: "Préparer une vue" }).click();
  await page.getByRole("textbox", { name: "Nom", exact: true }).fill("Clients actifs");
  await page.getByLabel("Nom technique, en anglais").fill("account");
  await expect(page.getByText("Cet objet n'est pas exposé en entier")).toBeVisible();
  const guard = page.getByLabel("Garder seulement (guard, facultatif)");
  await guard.selectOption("À moi");
  const publish = page.getByRole("button", { name: "Publier la vue" });
  await publish.click();
  await expect(page.getByText("est déjà pris par un objet ou une autre vue")).toBeVisible();
  await page.getByLabel("Nom technique, en anglais").fill("active_customers");
  await publish.click();
  await expect(page.getByText(/Ce guard contient/).first()).toBeVisible();
  await guard.selectOption("Clients");
  await expect(page.getByText("2 fiches sur 3")).toBeVisible();
  await page.getByRole("checkbox", { name: /› Nom$/ }).first().check();
  const preview = page.getByRole("table", { name: "4. Aperçu" });
  await expect(preview.getByText("Groupe Rivages").first()).toBeVisible();
  await shot(page, "feed-view");
  await publish.click();

  const view = page.getByRole("link", { name: "Clients actifs" });
  await expect(view).toBeVisible();
  await shot(page, "feed-page");
  await view.click();
  await expect(page.getByLabel("Nom technique, en anglais")).toHaveAttribute("readonly");
  await page.getByRole("checkbox", { name: /› Nom$/ }).first().uncheck();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const losing = page.getByRole("dialog", { name: "Retirer ces colonnes ?" });
  await losing.getByRole("button", { name: "Retirer les colonnes" }).click();
  await view.click();
  await page.getByRole("button", { name: "Supprimer la vue…" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer la vue" }).click();
  await expect(page.getByText("Aucune vue pour l'instant.")).toBeVisible();
});
