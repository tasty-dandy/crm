import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3137";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

// They share it, and its company.
test.describe.configure({ mode: "default" });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let all: Awaited<ReturnType<typeof norelia>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_actions", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
  all = await norelia();
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const steps = (page: Page) => page.getByRole("list", { name: "Étapes" });
const filled = (page: Page) => page.getByRole("region", { name: "Ce que l'action remplit" });

/** Says where the value of a field of the action comes from. */
async function fill(page: Page, name: string, from: string, value?: { typed: string } | string) {
  const field = filled(page).getByRole("group", { name, exact: true });
  await field.getByLabel("D'où vient sa valeur").selectOption(from);
  if (typeof value === "string") {
    await field.getByLabel(/^(Fiche|Champ à copier)$/).selectOption(value);
  } else if (value) {
    await field.getByLabel(/^(Valeur|Jours)$/).fill(value.typed);
  }
}

test("entering a step makes a delivery, then a ticket linked to it", async ({ browser }) => {
  test.setTimeout(240_000);
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  for (const [key, one, plural] of [
    ["delivery", "Livraison", "Livraisons"],
    ["ticket", "Ticket", "Tickets"],
  ]) {
    const object = { key, labels: labels(one!), plurals: labels(plural!) };
    await claire(copy.id, "POST", "/schemas/modules/support/objects", object);
  }
  const add = async (target: string, field: object) => {
    const { id } = await claire<{ id: string }>(copy.id, "PUT", `/schemas/tables/${target}`);
    await claire(copy.id, "POST", `/schemas/${id}/fields`, field);
  };
  await add("accounts", { key: "folder", type: "text", labels: labels("Dossier") });
  await add("m_support.delivery", { key: "day", type: "date", labels: labels("Jour") });
  await add("m_support.ticket", {
    key: "folder",
    type: "text",
    labels: labels("Numéro de dossier"),
    required: true,
  });
  await add("m_support.ticket", {
    key: "delivery",
    type: "link",
    labels: labels("Livraison"),
    target: "m_support.delivery",
  });
  await claire(copy.id, "POST", "/workflows/support", {
    key: "installation",
    labels: labels("Installation"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        {
          key: "ready",
          labels: labels("À préparer"),
          transitions: [{ button: { labels: labels("Lancer") }, to: "running" }],
        },
        { key: "running", labels: labels("En cours"), transitions: [] },
      ],
    },
  });
  const seller = await member(all, "Hugo", ["accounts.write"]);

  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/nos-modules/support`);
  const its = await opened(page, "Workflows");
  await its.getByRole("link", { name: "Installation", exact: true }).click(SLOW);
  await listed(page);
  await steps(page).getByRole("button", { name: /^En cours/ }).click(SLOW);

  // A ticket. What it needs is told before anything is saved.
  await button(page, "+ Ajouter une action").click();
  await gridOf(page).getByRole("button", { name: /^Créer une fiche/ }).click();
  await typed(page, "Objet").selectOption("Ticket");
  await expect(filled(page)).toContainText(
    "À régler avant d'enregistrer : Nom et Numéro de dossier.",
  );
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(filled(page).getByRole("group", { name: "Nom", exact: true })).toContainText(
    "À remplir.",
  );
  await fill(page, "Nom", "Valeur fixe", { typed: "Livrer la tireuse" });
  await fill(page, "Numéro de dossier", "Copiée d'une fiche", "Dossier");
  await expect(filled(page)).not.toContainText("À régler avant d'enregistrer");

  // A delivery, put before it.
  await button(page, "Revenir à « En cours »").click();
  await button(page, "+ Ajouter une action").click();
  await gridOf(page).getByRole("button", { name: /^Créer une fiche/ }).click();
  await typed(page, "Objet").selectOption("Livraison");
  await fill(page, "Nom", "Valeur fixe", { typed: "Livraison de la tireuse" });
  await fill(page, "Jour", "Date calculée", { typed: "3" });
  await button(page, "Plus tôt").click();
  const running = steps(page).getByRole("button", { name: /^En cours/ });
  await expect(running).toContainText(
    "1. Créer une fiche : Livraison « Livraison de la tireuse »2. Créer une fiche : Ticket « Livrer la tireuse »",
  );

  // The ticket is linked to it: it can no longer come first.
  await button(page, "Revenir à « En cours »").click();
  await gridOf(page).getByRole("button", { name: /Ticket « Livrer la tireuse »/ }).click();
  await fill(
    page,
    "Livraison",
    "Lien vers une fiche",
    "Action 1 · Livraison « Livraison de la tireuse »",
  );
  await button(page, "Plus tôt").click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(filled(page)).toContainText(
    "Cette valeur vient de l'action 2 en entrant dans « En cours », qui se fait après celle-ci. Placez-la avant.",
  );
  await button(page, "Plus tard").click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await page.reload();
  await listed(page);
  await expect(running).toContainText("2. Créer une fiche : Ticket « Livrer la tireuse »", SLOW);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Installation" });

  // The account has no folder: nothing is made, and it says why.
  const account = { name: "ACME", status: "customer", extended: {} };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", account);
  const hugo = await pageOf(browser, seller);
  await hugo.goto(`${recette}/comptes/${id}`);
  const card = hugo.getByRole("region", { name: "Installation", exact: true });
  await card.getByRole("button", { name: "Lancer", exact: true }).click(SLOW);
  await expect(card).toContainText("Le passage à « En cours » n'a pas pu se faire.");
  await expect(card).toContainText(
    "La fiche « Livrer la tireuse » (Ticket) n'a pas été créée. Champ « Numéro de dossier » : À remplir.",
  );
  await expect(card.locator("[aria-current=step]")).toHaveText("À préparer");

  // Once it has one, Hugo has them made without any right on the tickets.
  await hugo.getByRole("link", { name: "Modifier", exact: true }).click();
  await hugo.getByLabel(/^Dossier/).fill("D-7");
  await hugo.getByRole("button", { name: "Enregistrer la fiche", exact: true }).click();
  await card.getByRole("button", { name: "Lancer", exact: true }).click();
  await expect(card.locator("[aria-current=step]")).toHaveText("En cours");
  await page.goto(`${recette}/comptes/${id}`);
  await expect(page.getByText("Livraison, fiche créée : Livraison de la tireuse")).toBeVisible(SLOW);
  await page.getByRole("link", { name: "Ticket, fiche créée : Livrer la tireuse" }).click();
  await expect(
    page.getByText("a créé cette fiche depuis le workflow « Installation », à l'étape « En cours »"),
  ).toBeVisible(SLOW);
  await expect(page.getByRole("link", { name: "Livraison de la tireuse" })).toBeVisible();
  await expect(page.getByText("D-7")).toBeVisible();
  expect(failures).toEqual([]);
});

test("what an event could not do is told on the record, and can be tried again", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "calls", labels: labels("Appels"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  const schema = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/accounts");
  const field = { key: "code", type: "text", labels: labels("Référence") };
  await claire(copy.id, "POST", `/schemas/${schema.id}/fields`, field);
  const contacts = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/contacts");
  const needed = { ...field, labels: labels("Référence du contact"), required: true };
  await claire(copy.id, "POST", `/schemas/${contacts.id}/fields`, needed);
  const action = {
    key: "action_1",
    service: "crm:create_record",
    context: { object: "contact" },
    values: {
      last_name: { mode: "constant", value: "Dupont" },
      "extended.code": { mode: "copy", source: "record.extended.code" },
    },
  };
  await claire(copy.id, "POST", "/workflows/calls", {
    key: "welcome",
    labels: labels("Accueil"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [{ key: "only", labels: labels("Appel"), actions: [action], transitions: [] }],
    },
  });
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Accueil" });
  const account = { name: "ACME", status: "customer", extended: {} };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", account);
  const page = await pageOf(browser, all.token);
  await page.goto(`${HOME}/${copy.slug}/comptes/${id}`);
  const failed = page.getByRole("region", { name: "« Accueil » n'a pas pu démarrer" });
  await expect(failed).toContainText("Champ « Référence du contact » : À remplir.", SLOW);
  await expect(page.getByText("n'a pas pu démarrer le workflow « Accueil »")).toBeVisible();
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await page.getByLabel(/^Référence/).fill("R-7");
  await page.getByRole("button", { name: "Enregistrer la fiche", exact: true }).click();
  await failed.getByRole("button", { name: "Réessayer" }).click();
  await expect(failed).toHaveCount(0);
  const card = page.getByRole("region", { name: "Accueil", exact: true });
  await expect(card.locator("[aria-current=step]")).toHaveText("Appel");
  await expect(page.getByRole("link", { name: "Contact, fiche créée : Dupont" })).toBeVisible();
});
