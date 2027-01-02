import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3196";
const HOME = `http://${ADDRESS}`;

if (process.env["SHOTS"]) {
  test.use({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 2 });
}

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_arrivals", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });
const gridOf = (page: Page) => page.locator(".pg");
const shot = async (page: Page, name: string) => {
  if (!process.env["SHOTS"]) return;
  await page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true });
};

test("an event from elsewhere has the right record advance, and is made when it is missing", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await inCopy("POST", "/schemas/modules", module);
  const contacts = await inCopy<{ id: string }>("PUT", "/schemas/tables/contacts");
  await inCopy("POST", `/schemas/${contacts.id}/fields`, {
    key: "main_account",
    type: "link",
    target: "accounts",
    labels: labels("Compte principal"),
  });
  const resume = { button: { labels: labels("Reprendre") }, to: "running" };
  const { id } = await inCopy<{ id: string }>("POST", "/workflows/support", {
    key: "follow_up",
    labels: labels("Suivi"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        { key: "waiting", labels: labels("En attente"), transitions: [resume] },
        { key: "running", labels: labels("En cours"), transitions: [] },
      ],
    },
  });
  const recette = `${HOME}/${all.copy.slug}`;
  const page = await pageOf(browser, all.token);
  page.setDefaultTimeout(30_000);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(`${recette}/objets/workflows/${id}`);
  await listed(page);
  const grid = gridOf(page);
  const steps = page.getByRole("list", { name: "Étapes" });
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  const search = grid.getByLabel("Chercher un évènement");
  const add = async () => {
    await steps.getByRole("button", { name: /^En attente/ }).click();
    await grid.getByRole("button", { name: "Ajouter ce qui peut arriver" }).click();
  };

  // A contact leads to its account: the best link is there already.
  await add();
  await expect(grid).toContainText("Sur une fiche reliée");
  await shot(page, "1-choisir-l-evenement");
  await search.fill("contact modif");
  await expect(grid.getByRole("button", { name: "Un bouton sur la fiche" })).toHaveCount(0);
  await grid.getByRole("button", { name: "Contact · Modification", exact: true }).click();
  const link = grid.getByRole("combobox", { name: /Depuis\s: contact/i });
  await expect(link).toHaveValue("record.extended.main_account");
  await expect(grid).toContainText("Il arrive tout seul");
  await grid.getByLabel("Aller à", { exact: true }).selectOption("En cours");
  await shot(page, "2-la-fiche-qui-avance");

  // Looked for and missing: « Annuler » leads back without any, and nothing is lost.
  const looked = async () => {
    await add();
    await search.fill("Pièce reçue");
    await grid.getByRole("button", { name: /Créer « Pièce reçue »/ }).click();
    await expect(page.getByRole("textbox", { name: "Nom", exact: true })).toHaveValue("Pièce reçue");
  };
  await looked();
  await shot(page, "3-creer-l-evenement");
  await page.getByRole("link", { name: "Annuler" }).click();
  await expect(steps).toContainText("Contact · Modification toujours → En cours");
  await expect(steps).not.toContainText("Pièce reçue");

  await looked();
  await page.getByRole("textbox", { name: "Nom en anglais" }).fill("Part received");
  await page.getByRole("button", { name: "Créer et revenir" }).click();
  await expect(steps).toContainText("Support · Pièce reçue");
  await expect(steps).toContainText("Contact · Modification toujours → En cours");
  await expect(steps).toContainText("Rien ne le déclenche encore");
  await grid.getByLabel("Aller à", { exact: true }).selectOption("En cours");
  await shot(page, "4-de-retour");

  // By a value: no field is unique yet, and it says so.
  await grid.getByRole("radio", { name: "Par une valeur" }).check();
  await expect(grid).toContainText("Aucun champ de cette fiche n'est garanti unique");
  await shot(page, "5-par-une-valeur");
  await grid.getByRole("radio", { name: "Par un lien" }).check();
  await save.click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await inCopy("POST", "/environments/batch/close", { name: "Suivi" });

  const quai = await inCopy<{ id: string }>("POST", "/accounts", {
    name: "Brasserie du Quai",
    status: "customer",
    extended: {},
  });
  const contact = { first_name: "Claire", last_name: "Morvan", extended: { main_account: quai.id } };
  const claire = await inCopy<{ id: string; version: string }>("POST", "/contacts", { contact });
  await page.goto(`${recette}/comptes/${quai.id}`);
  const card = page.getByRole("region", { name: "Suivi", exact: true });
  await expect(card.locator("[aria-current=step]")).toHaveText("En attente");
  await inCopy("PUT", `/contacts/${claire.id}`, {
    version: claire.version,
    contact: { ...contact, last_name: "Morvan-Riou" },
  });
  // Nothing happened to the account itself: its page is read again.
  await expect(async () => {
    await page.reload();
    await expect(card.locator("[aria-current=step]")).toHaveText("En cours", { timeout: 2_000 });
  }).toPass();
  const history = page.locator("section", { has: page.getByRole("heading", { name: "Historique" }) });
  await expect(history).toContainText("Tout seul, à cause de");
  await shot(page, "6-historique");
  await history.getByRole("link", { name: /Claire Morvan-Riou/ }).first().click();
  await expect(page).toHaveURL(new RegExp(claire.id));
  expect(failures).toEqual([]);
});
