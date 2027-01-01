import type { Locator, Page } from "@playwright/test";
import { addProperty, type Company, expect, type Person, test } from "./company.ts";

type Value = { id: string; key: string; labels: { fr: string }; archived_at: string | null };

const ORIGINS = "/schemas/lists/origines/values";
const gridOf = (page: Page) => page.locator(".pg");
const button = (at: Page | Locator, name: string) => at.getByRole("button", { name, exact: true });
/** A field of a record, on its page. */
const factOf = (page: Page, name: string) =>
  page.locator(".facts > div").filter({ has: page.locator("dt", { hasText: name }) });

/** « Origine », whose values are chosen in a list. */
async function origins(admin: Person, more: object = {}) {
  await addProperty(admin, {
    key: "origin",
    labels: { fr: "Origine" },
    type: "list",
    multiple: false,
    new_list: { labels: { fr: "Origines" } },
    ...more,
  });
  for (const fr of ["Annuaire", "Salon", "Recommandation"]) {
    await admin.api("POST", ORIGINS, { labels: { fr } });
  }
}

const valueOf = async (admin: Person, key: string) =>
  (await admin.api<Value[]>("GET", ORIGINS)).find((value) => value.key === key)!;

async function withdraw(admin: Person, key: string) {
  const { id } = await valueOf(admin, key);
  await admin.api("POST", `${ORIGINS}/${id}/archive`);
}

const listAt = ({ slug }: Company) => `/${slug}/objets/account/tables/origines`;

test("a value is withdrawn, then put back", async ({ page, company }) => {
  const admin = await company.admin();
  await origins(admin);
  const ids = [];
  for (let i = 1; i <= 12; i++) {
    const { id } = await admin.account(`Brasserie ${i}`, { extended: { origin: "annuaire" } });
    ids.push(id);
  }
  const grid = gridOf(page);
  const dialog = page.getByRole("dialog");
  await admin.open(page, "objets/account/tables/origines");
  await expect(grid.getByRole("listitem").first()).toContainText("12 comptes");
  await grid.getByRole("button", { name: "Annuaire" }).click();
  for (const gone of ["Archiver", "Supprimer"]) await expect(button(grid, gone)).toHaveCount(0);
  await button(grid, "Retirer").click();
  await expect(dialog.getByRole("heading", { name: "Retirer « Annuaire » ?" })).toBeVisible();
  await expect(dialog).toContainText(
    "Elle ne sera plus proposée. 12 comptes l'ont et la gardent : leur fiche dira de la changer.",
  );
  // Nothing is done until then.
  await button(dialog, "Annuler").click();
  await expect(page.getByRole("button", { name: "Enregistré", exact: true })).toBeVisible();
  await button(grid, "Retirer").click();
  await button(dialog, "Retirer").click();
  await expect(grid.getByText("« Annuaire » est retirée.")).toBeVisible();
  await expect(grid.getByText(/^Retirée le .* par Claire Morvan\.$/)).toBeVisible();
  await expect(grid.getByText("12 comptes l'ont encore")).toBeVisible();
  await expect(button(grid, "Retirer")).toHaveCount(0);

  // One that nothing has goes the same way, and keeps its key.
  await page.goto(listAt(company));
  await grid.getByRole("button", { name: "Recommandation" }).click();
  await button(grid, "Retirer").click();
  await expect(dialog.getByText("Aucune fiche ne l'a.")).toBeVisible();
  await button(dialog, "Retirer").click();
  await expect(grid.getByText("« Recommandation » est retirée.")).toBeVisible();
  await expect(grid.getByText("recommandation", { exact: true })).toBeVisible();
  await page.goto(listAt(company));
  await expect(grid.getByRole("button", { name: "Valeurs (1)" })).toBeVisible();
  await expect(grid.getByRole("button", { name: "Valeurs retirées" })).toBeVisible();
  await expect(grid.getByRole("listitem")).toHaveText([/^Salon/, /^Annuaire/, /^Recommandation/]);

  // Every account still has it, and only the others are offered.
  await page.goto(`/${company.slug}/comptes/${ids[11]}`);
  await expect(factOf(page, "Origine")).toContainText("Annuaire À changer");
  const other = await admin.account("Cartonnages");
  await page.goto(`/${company.slug}/comptes/${other.id}/modifier`);
  await expect(page.getByLabel(/^Origine/).getByRole("option")).toHaveText([
    "Non renseigné",
    "Salon",
  ]);

  await page.goto(listAt(company));
  await grid.getByRole("button", { name: "Annuaire" }).click();
  await button(grid, "Remettre").click();
  await expect(
    grid.getByText("« Annuaire » est de nouveau proposée dans les fiches."),
  ).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${ids[11]}`);
  await expect(factOf(page, "Origine")).toContainText("Annuaire");
  await expect(page.getByText("À changer")).toHaveCount(0);
});

test("the page of a record asks for another value", async ({ page, company }) => {
  const admin = await company.admin();
  await origins(admin, { required: true });
  const { id } = await admin.account("Brasserie", { extended: { origin: "annuaire" } });
  await withdraw(admin, "annuaire");
  const origin = factOf(page, "Origine");
  const saved = () =>
    admin.api<{ website: string | null; extended: unknown }>("GET", `/accounts/${id}`);
  await admin.open(page, `comptes/${id}`);
  // In words, whoever does not tell the colours apart.
  await expect(origin.getByText("À changer", { exact: true })).toBeVisible();
  await expect(origin.getByText("« Annuaire » n'est plus proposée.")).toBeVisible();

  // Another field changes, even with this one required: the value stays, still to change.
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  const select = page.getByLabel("Origine", { exact: true });
  await expect(select).toHaveValue("annuaire");
  await expect(select.locator("option:checked")).toHaveText("Annuaire");
  await expect(select).toHaveAccessibleDescription("Cette valeur n'est plus proposée.");
  await expect(
    page.getByText("Vous pouvez enregistrer. « Origine » reste à changer."),
  ).toBeVisible();
  await page.getByLabel(/^Site web/).fill("https://brasserie.test");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(origin).toContainText("Annuaire À changer");
  expect(await saved()).toMatchObject({
    website: "https://brasserie.test",
    extended: { origin: "annuaire" },
  });

  // Then only this field, from the page.
  await origin.getByRole("button", { name: "Choisir une autre valeur" }).click();
  const dialog = page.getByRole("dialog", { name: "Origine" });
  const choice = dialog.getByLabel("Origine", { exact: true });
  await expect(dialog.getByRole("combobox")).toHaveCount(1);
  await expect(choice.locator("option:not([hidden])")).toHaveText([
    "Non renseigné",
    "Salon",
    "Recommandation",
  ]);
  await expect(dialog.getByText("Cette valeur n'est plus proposée.")).toBeVisible();
  await choice.selectOption("Salon");
  await expect(dialog.getByText("Cette valeur n'est plus proposée.")).toHaveCount(0);
  await button(dialog, "Enregistrer").click();
  await expect(origin).toContainText("Salon");
  await expect(page.getByText("À changer")).toHaveCount(0);
  expect((await saved()).extended).toEqual({ origin: "salon" });

  // As it was then, there is nothing to do.
  await page.getByRole("link", { name: "Voir la fiche à ce moment" }).nth(1).click();
  await expect(page.getByText("Fiche telle qu'elle était")).toBeVisible();
  await expect(origin).toContainText("Annuaire");
  await expect(page.getByText("À changer")).toHaveCount(0);
});

test("of several values, only the withdrawn one is to change", async ({ page, company }) => {
  const admin = await company.admin();
  await origins(admin, { multiple: true });
  const extended = { origin: ["salon", "annuaire"] };
  const { id } = await admin.account("Brasserie", { extended });
  await withdraw(admin, "annuaire");
  await admin.open(page, `comptes/${id}`);
  const origin = factOf(page, "Origine");
  await expect(origin.locator(".pre")).toHaveText("Salon, Annuaire À changer");
  await origin.getByRole("button", { name: "Choisir une autre valeur" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("listitem")).toHaveText([/^Salon✕$/, /^Annuaire · à changer✕$/]);
  await expect(dialog.getByLabel("Ajouter : Origine").getByRole("option")).toHaveText([
    "Choisir",
    "Recommandation",
  ]);
  await button(dialog, "Retirer Annuaire").click();
  await button(dialog, "Enregistrer").click();
  await expect(origin.locator(".pre")).toHaveText("Salon");
  await expect(page.getByText("À changer")).toHaveCount(0);
});

test("a withdrawn value is put back rather than made again", async ({ page, company }) => {
  const admin = await company.admin();
  await origins(admin);
  await admin.account("Brasserie", { extended: { origin: "annuaire" } });
  await withdraw(admin, "annuaire");
  const { id } = await valueOf(admin, "annuaire");
  const grid = gridOf(page);
  await admin.open(page, "objets/account/tables/origines");
  await button(grid, "Ajouter une valeur").click();
  await expect(page.getByRole("heading", { name: "Nouvelle valeur" })).toBeVisible();
  const name = page.getByLabel("Nom", { exact: true });
  await name.fill("annuaire");
  await page.getByLabel("Nom en anglais", { exact: true }).fill("Directory");
  await button(grid, "Ajouter").click();
  await expect(
    grid.getByText("« Annuaire » a été retirée de cette liste : remettez-la."),
  ).toBeVisible();
  await expect(grid.getByText("1 compte l'a encore.")).toBeVisible();
  await expect(name).toHaveAttribute("aria-invalid", "true");
  // Another name is another value.
  await name.fill("Annuaires");
  await expect(button(grid, "Ajouter")).toBeVisible();
  await name.fill("Annuaire");
  await button(grid, "Ajouter").click();
  await button(grid, "Remettre « Annuaire »").click();
  await expect(
    grid.getByText("« Annuaire » est de nouveau proposée dans les fiches."),
  ).toBeVisible();
  await button(grid, "Fermer").click();
  await expect(grid.getByRole("listitem")).toHaveCount(3);
  expect(await valueOf(admin, "annuaire")).toMatchObject({ id, archived_at: null });
});

test("what a value contains goes and comes back with it", async ({ page, company }) => {
  const admin = await company.admin();
  const trade = await admin.industry("Commerce");
  for (const name of ["Gros", "Détail", "Ambulant"]) await admin.industry(name, trade.id);
  await admin.industry("Industrie");
  const all = await admin.api<Value[]>("GET", "/accounts/industries");
  const alone = all.find(({ labels }) => labels.fr === "Ambulant")!;
  await admin.api("POST", `/accounts/industries/${alone.id}/archive`);
  const retail = all.find(({ labels }) => labels.fr === "Détail")!;
  const { id } = await admin.account("Brasserie", { industry: retail.key });

  await admin.open(page, "objets/account/tables/accounts.industries");
  const grid = gridOf(page);
  const dialog = page.getByRole("dialog");
  await grid.getByRole("button", { name: "Commerce" }).first().click();
  await button(grid, "Retirer").click();
  await expect(dialog).toContainText(
    "Ce qu'elle contient ne sera plus proposé non plus : « Gros » et « Détail ».",
  );
  await expect(dialog).toContainText("Fiches concernées, avec ce qu'elle contient : 1 compte.");
  await button(dialog, "Retirer").click();
  await expect(button(grid, "Remettre")).toBeVisible();

  const other = await admin.account("Cartonnages");
  await page.goto(`/${company.slug}/comptes/${other.id}/modifier`);
  await expect(page.getByLabel(/^Secteur/).getByRole("option")).toHaveText([
    "Sans secteur",
    "Industrie",
  ]);
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(factOf(page, "Secteur")).toContainText("Commerce › Détail À changer");

  await page.goto(`/${company.slug}/objets/account/tables/accounts.industries`);
  await grid.getByRole("button", { name: "Commerce" }).first().click();
  await button(grid, "Remettre").click();
  await expect(
    grid.getByText("« Commerce » est de nouveau proposée dans les fiches."),
  ).toBeVisible();
  await page.goto(`/${company.slug}/objets/account/tables/accounts.industries`);
  await expect(grid.getByRole("listitem")).toHaveText([
    /^Commerce/,
    /^Gros/,
    /^Détail/,
    /^Industrie/,
    /^Commerce › Ambulant/,
  ]);
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(factOf(page, "Secteur")).toContainText("Commerce › Détail");
  await expect(page.getByText("À changer")).toHaveCount(0);
});

test("who cannot change the record sees what is to change", async ({ page, company }) => {
  const admin = await company.admin();
  await origins(admin);
  const { id } = await admin.account("Brasserie", { extended: { origin: "annuaire" } });
  await withdraw(admin, "annuaire");
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  await marc.open(page, `comptes/${id}`);
  await expect(factOf(page, "Origine")).toContainText("Annuaire À changer");
  await expect(page.getByRole("button", { name: "Choisir une autre valeur" })).toHaveCount(0);
});
