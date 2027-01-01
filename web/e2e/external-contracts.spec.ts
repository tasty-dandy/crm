import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { MESSAGING, postal, type Site, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3167";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;

test.beforeAll(async () => {
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("external_contracts", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  site.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const methods = (page: Page) => page.getByRole("region", { name: "Méthodes" });

test("a module has the contract of a site, and only moves to another when someone says so", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  await postal(all);
  site.state.contract = MESSAGING;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  await page.goto(`${HOME}/${all.copy.slug}/objets/nos-modules/postal`);
  const family = await opened(page, "Contrats externes");
  await expect(family).toContainText("Un contrat externe décrit ce qu'un autre logiciel sait faire.");
  await family.getByRole("link", { name: "Nouveau contrat externe" }).click(SLOW);

  // One that is of no use says why.
  const address = page.getByLabel("Adresse du contrat");
  await address.fill(`${site.state.url}/nothing`, SLOW);
  site.state.mood = "nothing";
  await page.getByRole("button", { name: "Lire le contrat" }).click();
  const refusal = page.getByRole("alert").filter({ hasText: "Contrat illisible." });
  await expect(refusal).toContainText("Ce n'est pas un contrat OpenAPI.");
  await expect(refusal).toContainText("Rien n'est enregistré.");
  site.state.mood = "well";

  await address.fill(`${site.state.url}/openapi.yaml`);
  await expect(refusal).toBeHidden();
  await address.press("Enter");
  await expect(page.getByText("Messagerie, version 2.1 : 3 méthodes.")).toBeVisible();
  await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Messagerie");
  await page.getByLabel("Site appelé").selectOption(`${site.state.url}/test`);
  // Its category is not in the list yet: nothing is lost while it is made.
  await page.getByRole("button", { name: "Ajouter une catégorie" }).click();
  const category = page.getByRole("dialog", { name: "Nouvelle catégorie de services" });
  await category.getByLabel("Nom", { exact: true }).fill("Service de SMS");
  await category.getByLabel("Nom en anglais").fill("SMS service");
  await expect(category).toContainText("sms_service");
  await category.getByRole("button", { name: "Créer la catégorie" }).click();
  await expect(category).toBeHidden();
  await expect(page.getByLabel("Catégorie (facultatif)")).toHaveValue("sms_service");
  await expect(page.getByLabel("Site appelé")).toHaveValue(`${site.state.url}/test`);
  await page.getByRole("button", { name: "Ajouter le contrat" }).click();

  const grid = gridOf(page);
  const version = grid.locator(".pg-line").filter({ hasText: "Version du contrat" });
  await expect(grid.getByRole("heading", { name: "Messagerie" })).toBeVisible(SLOW);
  await expect(grid).toContainText("Le contrat est ajouté.");
  await expect(grid).toContainText("Clé dans l'en-tête Authorization (Bearer)");
  await expect(version).toContainText("2.1");
  await expect(family.getByRole("link", { name: "Messagerie" })).toHaveAttribute("aria-current", "true");

  // All its methods are there. One tells what it asks for and answers.
  await expect(methods(page).getByText("3 méthodes")).toBeVisible();
  await methods(page).getByLabel("Chercher une méthode").fill("envoyer");
  await expect(methods(page).getByText("1 sur 3")).toBeVisible();
  await methods(page).getByRole("button", { name: "POST /messages" }).click();
  const asked = methods(page).getByRole("region", { name: "Ce qu'elle demande" });
  await expect(asked.getByRole("row", { name: /^to / })).toContainText("obligatoire");
  await expect(asked.getByRole("row", { name: /^subject/ })).toContainText("facultatif");
  await expect(asked).toContainText("Le numéro du destinataire");
  const answered = methods(page).getByRole("region", { name: "Ce qu'elle répond" });
  await expect(answered.getByRole("row", { name: /^id/ })).toContainText("texte");

  // The list of the company: one that has a contract stays, and can have another name.
  await expect(grid.getByLabel("Catégorie")).toHaveValue("sms_service");
  const contract = page.url();
  const categories = await opened(page, "Catégories de services");
  await categories.getByRole("link", { name: "Voir la liste" }).click();
  const line = page.getByRole("row", { name: /Service de SMS/ });
  await expect(line).toContainText("Messagerie");
  await line.getByRole("button", { name: "Supprimer" }).click();
  const kept = page.getByRole("dialog");
  await expect(kept.getByRole("link", { name: "Messagerie" })).toBeVisible();
  await kept.getByRole("button", { name: "Fermer" }).click();
  await line.getByRole("link", { name: "Service de SMS" }).click();
  const renaming = page.getByRole("dialog", { name: "Renommer « Service de SMS »" });
  await renaming.getByLabel("Nom", { exact: true }).fill("SMS");
  await renaming.getByRole("button", { name: "Enregistrer" }).click();
  await expect(renaming).toBeHidden();
  await expect(page.getByRole("row", { name: /^SMS/ })).toContainText("sms_service");
  await page.goto(contract);
  await grid.getByLabel("Catégorie").selectOption("", SLOW);
  await grid.getByLabel("Nom", { exact: true }).press("Enter");
  await expect(grid).toContainText("Modifications enregistrées.");
  await categories.getByRole("link", { name: "Voir la liste" }).click();
  await page.getByRole("row", { name: /^SMS/ }).getByRole("button", { name: "Supprimer" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer la catégorie" }).click();
  await expect(page.getByRole("heading", { name: "Aucune catégorie" })).toBeVisible();
  await page.goto(contract);
  await expect(version).toContainText("2.1", SLOW);

  // Nothing changed, then something did.
  await button(page, "Relire le contrat").click();
  await expect(grid).toContainText("Le contrat n'a pas changé.");
  site.state.contract = MESSAGING.replace('version: "2.1"', 'version: "2.2"')
    .replace("required: [to, body]", "required: [to, body, subject]")
    .replace("  /contacts:", "  /people:");
  await button(page, "Relire le contrat").click();
  const dialog = page.getByRole("dialog", { name: "Le contrat a changé" });
  await expect(dialog).toContainText("Vous utilisez la version 2.1. Le site publie la version 2.2.");
  await expect(dialog).toContainText("1 méthode modifiée");
  await expect(dialog).toContainText("1 méthode supprimée");
  await expect(dialog).toContainText("1 méthode ajoutée");
  await dialog.getByRole("button", { name: "Garder la 2.1" }).click();
  await expect(dialog).toBeHidden();
  await expect(version).toContainText("2.1");
  await button(page, "Relire le contrat").click();
  await dialog.getByRole("button", { name: "Passer à la 2.2" }).click();
  await expect(grid).toContainText("Vous utilisez maintenant la version 2.2.");
  await methods(page).getByLabel("Chercher une méthode").fill("people");
  await expect(methods(page).getByText("1 sur 3")).toBeVisible();

  // Its name is changed here, and it leaves when nothing uses it.
  await grid.getByLabel("Nom", { exact: true }).fill("Messages");
  await grid.getByLabel("Nom", { exact: true }).press("Enter");
  await expect(grid).toContainText("Modifications enregistrées.");
  await expect(family.getByRole("link", { name: "Messages" })).toBeVisible();
  await button(page, "Supprimer").click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer le contrat" }).click();
  await expect(family).toContainText("Un contrat externe décrit", SLOW);

  // One is given as a file too, and read again in another one.
  await family.getByRole("link", { name: "Nouveau contrat externe" }).click();
  await page.getByLabel("Un fichier").check(SLOW);
  const file = (text: string) => ({
    name: "messagerie.yaml",
    mimeType: "application/yaml",
    buffer: Buffer.from(text),
  });
  // A file is nowhere: it names its site in full.
  const input = page.locator('input[type="file"]');
  await input.setInputFiles(file(MESSAGING));
  await expect(page.getByRole("alert")).toContainText("Ce contrat ne nomme aucun site");
  const whole = MESSAGING.replace("url: /v2", `url: "${site.state.url}/v2"`);
  await input.setInputFiles(file(whole));
  await expect(page.getByText("Messagerie, version 2.1 : 3 méthodes.")).toBeVisible();
  await page.getByRole("button", { name: "Ajouter le contrat" }).click();
  await expect(grid).toContainText("Le contrat est ajouté.", SLOW);
  await input.setInputFiles(file(whole));
  await expect(grid).toContainText("Le contrat n'a pas changé.");
  expect(failures).toEqual([]);
});
