import type { Page } from "@playwright/test";
import { act, expect, nameIt, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3197";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

test.use({ actionTimeout: 15_000 });

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("specializations", ADDRESS, {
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

const TICKETS = "/records/support/ticket";
const TABLE = "m_support.ticket__breakdown";

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const partOf = (page: Page, name: string | RegExp) =>
  page.locator("section.card", { has: page.getByRole("heading", { name, exact: true }) });

async function shot(page: Page, name: string) {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test("some tickets have a part of their own, as long as they meet its guard", async ({ browser }) => {
  test.slow();
  const { claire, copy, token } = await norelia();
  const inCopy = <T = { id: string }>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const fieldOf = async (table: string, key: string, name: string) => {
    const { id } = await inCopy("PUT", `/schemas/tables/${table}`);
    const input = { key, labels: { fr: name }, type: "text", required: true, multiple: false };
    await inCopy("POST", `/schemas/${id}/fields`, input);
  };
  const is = (value: string) => ({
    matching: "all",
    conditions: [{ type: "field", field: "extended.category", is: "is", value }],
  });
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", {
    key: "support",
    labels: { fr: "Support" },
    descriptions: {},
    needs: [],
  });
  await inCopy("POST", "/schemas/modules/support/objects", {
    key: "ticket",
    labels: { fr: "Ticket" },
    plurals: { fr: "Tickets" },
  });
  await fieldOf("m_support.ticket", "category", "Catégorie");
  for (const [key, name] of [["hardware", "Ticket matériel"], ["software", "Ticket logiciel"]] as const) {
    await inCopy("POST", "/guards", { key, labels: { fr: name }, object: "m_support:ticket", definition: is(name) });
  }
  await inCopy("POST", "/environments/batch/close", { name: "Tickets" });
  const ticket = (name: string, category: string) =>
    inCopy("POST", TICKETS, { name, assigned_user_id: null, extended: { category } });
  const first = await ticket("Serveur en panne", "Ticket matériel");
  await ticket("Écran noir", "Ticket matériel");
  await ticket("Mot de passe", "Ticket logiciel");
  await inCopy("POST", "/environments/batch");

  // From the object in the diagram, with the guard chosen or made on the way.
  const page = await pageOf(browser, token);
  await page.setViewportSize({ width: 1500, height: 950 });
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/m_support%3Aticket`);
  await shows(page, "Tickets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Ticket" });
  await diagram.getByRole("button", { name: "Tickets, Objet", exact: true }).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Ajouter une spécialisation", exact: true }).click();
  await shows(page, "Nouvelle spécialisation");
  await nameIt(page, "Panne", "Breakdown");
  const guard = gridOf(page).getByRole("combobox", { name: "Guard", exact: true });
  await expect(gridOf(page).getByText("3 tickets sur 3.")).toBeVisible();
  await guard.selectOption({ label: "Ticket matériel" });
  await expect(gridOf(page).getByText("Catégorie est « Ticket matériel ». 2 tickets sur 3.")).toBeVisible();
  await shot(page, "specialisation-nouvelle");
  await button(page, "Voir le guard").click();
  await expect(page).toHaveURL(/\/objets\/guards\/[0-9a-f-]+\?/);
  await page.locator("a.back", { hasText: "Panne" }).click();
  await shows(page, "Nouvelle spécialisation");
  await button(page, "Créer la spécialisation").click();
  await shows(page, "Panne");
  await expect(gridOf(page).getByText("La spécialisation est créée.")).toBeVisible();
  await expect(gridOf(page).getByText("Spécialisation de « Ticket »")).toBeVisible();
  const link = diagram.getByRole("button", { name: "Panne → Tickets, si « Ticket matériel »", exact: true });
  await expect(link).toBeVisible();
  await expect(diagram.locator(".dg-end", { hasText: "matériel" })).toBeVisible();
  await expect(page.getByText("Trait pointillé : la spécialisation existe")).toBeVisible();
  await expect(page.locator(".objects-side").getByRole("link", { name: "Panne", exact: true })).toHaveAttribute("aria-current", "true");
  await act(page, "Ajouter un champ");
  await shows(page, "Nouveau champ");
  await nameIt(page, "N° de série", "Serial number");
  await gridOf(page).getByLabel("Obligatoire", { exact: true }).selectOption("Oui");
  await button(page, "Créer le champ").click();
  await expect(gridOf(page).getByText("Le champ « N° de série » est créé.")).toBeVisible(SLOW);
  await page.goto(`${recette}/objets/m_support%3Aticket/tables/${TABLE}`);
  await shows(page, "Panne");
  await expect(gridOf(page).getByText("2 tickets sur 3.")).toBeVisible();
  await shot(page, "specialisation-reglage");

  // Another guard: someone agrees first.
  await guard.selectOption({ label: "Ticket logiciel" });
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Changer le guard « Ticket matériel » ?" });
  await expect(dialog).toContainText("2 tickets n'auront plus « Panne ». Ce qui est déjà rempli est gardé.");
  await shot(page, "specialisation-guard");
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await guard.selectOption({ label: "Ticket matériel" });
  await inCopy("POST", "/environments/batch/close", { name: "Panne" });

  // On a record: the part is there, and comes and goes while typing.
  await page.goto(`${recette}/fiches/support/ticket/${first.id}`);
  const part = partOf(page, "Panne");
  await expect(part).toBeVisible(SLOW);
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  const serial = page.getByLabel("N° de série");
  const category = page.getByLabel("Catégorie");
  await serial.fill("X1");
  await category.fill("Ticket logiciel");
  await expect(serial).toHaveCount(0);
  await category.fill("Ticket matériel");
  await expect(serial).toHaveValue("X1");
  await shot(page, "specialisation-saisie");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(part.getByText("X1", { exact: true })).toBeVisible();
  await expect(page.getByText("Panne, N° de série : vide → X1")).toBeVisible();

  // It no longer applies: what is there is kept, and only read.
  await page.getByRole("link", { name: "Modifier", exact: true }).click();
  await category.fill("Ticket logiciel");
  await expect(page.getByText("Ne s'applique plus")).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Serveur en panne", exact: true })).toBeVisible();
  const gone = partOf(page, /Panne · Ne s'applique plus/);
  await expect(gone.getByText("X1", { exact: true })).toBeVisible();
  await shot(page, "specialisation-inactive");

  // A new one: both are made together.
  await page.goto(`${recette}/fiches/support/ticket/nouveau`);
  await page.getByLabel("Nom", { exact: true }).fill("Clavier");
  await expect(serial).toHaveCount(0);
  await category.fill("Ticket matériel");
  await serial.fill("X2");
  await page.getByRole("button", { name: "Créer la fiche", exact: true }).click();
  await expect(partOf(page, "Panne").getByText("X2", { exact: true })).toBeVisible(SLOW);

  // One that it is not about: nothing, and no hole.
  const other = await ticket("Autre", "Ticket logiciel");
  await page.goto(`${recette}/fiches/support/ticket/${other.id}`);
  await expect(page.getByText("Ticket logiciel", { exact: true })).toBeVisible(SLOW);
  await expect(page.getByText("Panne")).toHaveCount(0);

  // The guard itself changes: it tells how many lose it.
  await inCopy("POST", "/environments/batch");
  await page.goto(`${recette}/objets/guards`);
  await page.getByRole("region", { name: "Tickets" }).getByRole("link", { name: "Ticket matériel", exact: true }).click();
  // The list of the objects beside may show it too.
  await expect(gridOf(page).getByRole("link", { name: "Panne", exact: true })).toBeVisible(SLOW);
  await page.getByLabel("Valeur", { exact: true }).fill("Rien");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const changing = page.getByRole("dialog");
  await expect(changing).toContainText("2 tickets n'auront plus « Panne ».");
  await shot(page, "specialisation-guard-change");
  await changing.getByRole("button", { name: "Annuler" }).click();
});
