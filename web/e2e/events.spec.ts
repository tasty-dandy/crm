import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { INSTALLATION, sales } from "./installation.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3138";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("events", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);

const grid = (page: Page, name: string) =>
  page.locator(".pg").filter({ has: page.getByRole("heading", { name, exact: true }) });
const shot = (page: Page, name: string) =>
  process.env["SHOTS"]
    ? page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true })
    : undefined;

test("an event is made with its fields, and all of them are in one list", async ({ browser }) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const { claire, copy, production } = all;
  await sales(all);
  await claire(copy.id, "POST", "/workflows/sales", INSTALLATION);
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  // Without any, the page says what they are for.
  await page.goto(`${recette}/objets/nos-modules/sales`);
  const its = await opened(page, "Évènements");
  await expect(its.getByText("Rien pour l'instant")).toBeVisible();
  await its.getByRole("link", { name: "Tous les évènements" }).click();
  await expect(page.getByText(/^Aucun évènement fonctionnel\. Un évènement/)).toBeVisible(SLOW);
  const standard = page.getByRole("table", { name: /^Standard/ });
  await expect(standard.getByRole("row", { name: /^Fiche créée/ })).toContainText("Installation");
  await expect(standard.getByRole("row", { name: /^Fiche archivée/ })).toContainText("Personne");
  // They are of every module: the one where someone was stays on the left, and leads back.
  const onLeft = page.getByRole("combobox", { name: "Module", exact: true }).first();
  const left = onLeft.locator("option:checked");
  await expect(left).toHaveText("Ventes");
  await page.reload();
  await expect(left).toHaveText("Ventes", SLOW);
  await shot(page, "evenements-module");
  await page.getByRole("link", { name: "Vers Ventes" }).click();
  await expect(page).toHaveURL(/\/objets\/nos-modules\/sales$/);
  // So does the main menu, whatever was opened meanwhile.
  await page.getByRole("link", { name: "Comptes", exact: true }).click();
  await expect(page).toHaveURL(/\/comptes$/);
  await page.getByRole("link", { name: "Modules", exact: true }).click();
  await expect(page).toHaveURL(/\/objets\/nos-modules\/sales$/);
  await its.getByRole("link", { name: "Tous les évènements" }).click();
  const create = page.locator(".building").getByRole("link", { name: "Nouvel évènement" });
  await create.click();

  const making = grid(page, "Nouvel évènement");
  await expect(making).toBeVisible(SLOW);
  await expect(making.getByLabel("Module", { exact: true })).toHaveValue("sales");
  await making.getByLabel("Nom", { exact: true }).fill("Installation demandée");
  await making.getByLabel("Nom en anglais", { exact: true }).fill("Installation requested");
  await expect(making.getByText("sales.installation_requested", { exact: true })).toBeVisible();
  await making.getByLabel("Module", { exact: true }).selectOption("Ventes");
  // For a workflow, the key says so.
  const workflow = making.getByLabel("Workflow", { exact: true });
  await workflow.selectOption("Installation");
  await expect(
    making.getByText("sales.installation.installation_requested", { exact: true }),
  ).toBeVisible();
  await shot(page, "evenement-workflow");
  await workflow.selectOption("Aucun");
  await making.getByRole("button", { name: "Créer l'évènement" }).click();

  // Its fields are set as those of a table.
  const event = grid(page, "Installation demandée");
  await expect(event).toContainText("L'évènement est créé.", SLOW);
  await expect(its.getByRole("link", { name: "Installation demandée" })).toBeVisible();
  const fields = page.getByRole("region", { name: "Ses champs" });
  await expect(fields).toContainText("Aucun champ");
  await fields.getByRole("link", { name: "Ajouter un champ" }).click();
  const adding = grid(page, "Nouveau champ");
  await expect(adding).toBeVisible();
  const types = adding.getByLabel("Type", { exact: true });
  await expect(types.getByRole("option", { name: /^Lien/ })).toHaveCount(0);
  await adding.getByLabel("Nom", { exact: true }).fill("Date souhaitée");
  await adding.getByLabel("Nom en anglais", { exact: true }).fill("Requested date");
  await types.selectOption("Date");
  await adding.getByLabel("Obligatoire").selectOption("Oui");
  await adding.getByRole("button", { name: "Créer le champ" }).click();
  await expect(fields).toContainText("Date souhaitée Date, obligatoire");
  await expect(grid(page, "Date souhaitée")).toContainText("est créé.");

  await fields.getByRole("link", { name: "Ajouter un champ" }).click();
  await adding.getByLabel("Nom", { exact: true }).fill("E-mail du site");
  await adding.getByLabel("Nom en anglais", { exact: true }).fill("Site email");
  await adding.getByLabel("Norme").selectOption("E-mail");
  await adding.getByRole("button", { name: "Créer le champ" }).click();
  await expect(fields).toContainText("E-mail du site Texte, facultatif");
  // Its page comes a moment later, and starts the names of the event again.
  await expect(grid(page, "E-mail du site")).toContainText("est créé.");
  await shot(page, "evenement-champ");

  // The name changes, the key does not.
  await event.getByLabel("Nom", { exact: true }).fill("Installation voulue");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const renamed = grid(page, "Installation voulue");
  await expect(renamed).toContainText("Modifications enregistrées.");
  await expect(renamed.getByText("sales.installation_requested", { exact: true })).toBeVisible();

  await page.getByRole("link", { name: "Tous les évènements" }).click();
  const own = page.getByRole("table", { name: "Fonctionnels" });
  await expect(own.getByRole("row", { name: /^Installation voulue/ })).toContainText(
    "Module « Ventes »Pas encore utiliséPersonne",
  );
  await shot(page, "evenements-liste");

  // The same key again: it says where it is.
  await create.click();
  await making.getByLabel("Nom", { exact: true }).fill("Autre");
  await making.getByLabel("Nom en anglais", { exact: true }).fill("Installation requested");
  await making.getByLabel("Module", { exact: true }).selectOption("Ventes");
  await making.getByRole("button", { name: "Créer l'évènement" }).click();
  await expect(making).toContainText(
    "est déjà celle de l'évènement « Installation voulue », dans le module « Ventes ».",
  );
  await making.getByRole("link", { name: "Annuler" }).click();
  await page.getByRole("button", { name: "Quitter sans enregistrer" }).click();

  // Whoever does not make modules reads everything and changes nothing.
  const hugo = await pageOf(browser, await member(all, "Hugo", ["schemas.write"]));
  await hugo.goto(`${recette}/objets/evenements`);
  await expect(hugo.getByRole("link", { name: "Installation voulue" })).toBeVisible(SLOW);
  await expect(hugo.getByRole("link", { name: "Nouvel évènement" })).toHaveCount(0);
  await hugo.getByRole("table").getByRole("link", { name: "Installation voulue" }).click();
  await hugo.getByRole("link", { name: "Date souhaitée" }).click();
  await expect(grid(hugo, "Date souhaitée")).toBeVisible();
  await expect(grid(hugo, "Installation voulue").getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  const inGrid = grid(hugo, "Date souhaitée");
  for (const one of [
    hugo.getByRole("button", { name: "Enregistrer" }),
    inGrid.getByRole("button", { name: "Supprimer" }),
  ]) {
    await expect(one).toHaveAttribute("aria-disabled", "true");
  }
  await expect(hugo.getByRole("link", { name: "Ajouter un champ" })).toHaveCount(0);
  await hugo.context().close();
  // Nor does the production.
  await page.goto(`${HOME}/${production.slug}/objets/evenements`);
  await expect(page.getByRole("heading", { name: "Évènements", level: 2 })).toBeVisible(SLOW);
  await expect(page.getByRole("link", { name: "Nouvel évènement" })).toHaveCount(0);

  // A field goes, then the event.
  await page.goto(`${recette}/objets/evenements`);
  await own.getByRole("link", { name: "Installation voulue" }).click(SLOW);
  await fields.getByRole("link", { name: "E-mail du site" }).click();
  await grid(page, "E-mail du site").getByRole("button", { name: "Supprimer" }).click();
  await page.getByRole("dialog").getByRole("button", { name: /^Supprimer/ }).click();
  await expect(fields).not.toContainText("E-mail du site");
  await renamed.getByRole("button", { name: "Supprimer" }).click();
  await page.getByRole("dialog").getByRole("button", { name: /^Supprimer/ }).click();
  await expect(page.getByText(/^Aucun évènement fonctionnel\./)).toBeVisible(SLOW);
  expect(failures).toEqual([]);
  await page.close();
});
