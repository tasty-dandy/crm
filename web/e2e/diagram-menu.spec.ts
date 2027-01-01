import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3188";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("diagram_menu", ADDRESS, {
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

const diagramOf = (page: Page) => page.getByRole("region", { name: /^Diagramme/ });
const shows = (page: Page, name: string) =>
  expect(page.locator(".pg").getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const RIGHT = { button: "right" } as const;

test("the right button deletes, adds and opens from the diagram", async ({ browser }) => {
  test.slow();
  const { claire, copy, token } = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const named = (key: string, name: string) => ({ key, labels: { fr: name } });
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/schemas/modules", { ...named("tickets", "Tickets"), descriptions: {}, needs: [] });
  await inCopy("POST", "/schemas/modules/tickets/objects", {
    ...named("ticket", "Ticket"),
    plurals: { fr: "Tickets" },
  });
  const schema = await inCopy<{ id: string }>("PUT", "/schemas/tables/m_tickets.ticket");
  for (const [key, name] of [["subject", "Sujet"], ["floor", "Étage"]] as const) {
    await inCopy("POST", `/schemas/${schema.id}/fields`, {
      ...named(key, name),
      type: "text",
      multiple: false,
      required: false,
      nested_schema_id: null,
      position: null,
    });
  }
  // Records wait until the settings are closed.
  await inCopy("POST", "/environments/batch/close", { name: "Tickets" });
  await inCopy("POST", "/records/tickets/ticket", {
    name: "Panne",
    assigned_user_id: null,
    extended: { subject: "Imprimante" },
  });
  await inCopy("POST", "/environments/batch");

  const page = await pageOf(browser, token);
  await page.goto(`${HOME}/${copy.slug}/objets/m_tickets:ticket`);
  const diagram = diagramOf(page);
  const menu = page.getByRole("menu");
  const item = (name: string) => menu.getByRole("menuitem", { name, exact: true });
  const title = diagram.getByRole("button", { name: "Tickets, Objet" });
  const floor = diagram.getByRole("button", { name: /^Étage/ });
  await expect(floor).toBeVisible(SLOW);

  // A field: the same question as in its grid. Giving up keeps it, and a reload does not ask again.
  await floor.click(RIGHT);
  await expect(menu).toHaveAccessibleName("Étage");
  await expect(menu.getByRole("menuitem")).toHaveText(["Supprimer"]);
  await item("Supprimer").click();
  const dialog = page.getByRole("dialog", { name: /Étage/ });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await page.reload();
  await shows(page, "Étage");
  await expect(dialog).toHaveCount(0);
  // Also where its grid is open already.
  await floor.click(RIGHT);
  await item("Supprimer").click();
  await dialog.getByRole("button", { name: "Supprimer le champ" }).click();
  await expect(floor).toHaveCount(0);

  // One that has values is archived instead, and what the CRM supplies stays.
  await diagram.getByRole("button", { name: /^Sujet/ }).click(RIGHT);
  await expect(menu).toContainText("ce champ s'archive");
  await expect(menu.getByRole("menuitem")).toHaveText(["Archiver"]);
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await diagram.getByRole("button", { name: /^Responsable/ }).click(RIGHT);
  await expect(menu).toContainText("Fourni par le CRM");
  await expect(menu.getByRole("menuitem")).toHaveCount(0);
  // A click anywhere else closes it.
  await page.mouse.click(5, 5);
  await expect(menu).toHaveCount(0);

  // With the keyboard, on the object. The focus comes back.
  await title.focus();
  await page.keyboard.press("Shift+F10");
  await expect(menu.getByRole("menuitem")).toHaveText([
    "Voir les fiches",
    "Ajouter un champ",
    "Ajouter une table liée",
    "Ajouter une spécialisation",
    "Nouvelle règle de dédoublonnage",
    "Ajouter une donnée de référence",
    "Supprimer",
  ]);
  await expect(item("Voir les fiches")).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(item("Supprimer")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(title).toBeFocused();
  await title.click(RIGHT);
  await item("Voir les fiches").click();
  await expect(page).toHaveURL(/\/fiches\/tickets\/ticket$/);
  await page.goBack();

  // The background: dragging with the same button moves the whole, and opens nothing.
  const box = (await diagram.boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + 12];
  await expect(title).toBeVisible();
  await page.mouse.move(x, y);
  await page.mouse.down(RIGHT);
  await page.mouse.move(x + 40, y + 30, { steps: 4 });
  await page.mouse.up(RIGHT);
  await expect(menu).toHaveCount(0);
  await page.mouse.click(x, y, RIGHT);
  await expect(menu.getByRole("menuitem")).toHaveText([
    "Ajouter une table",
    "Ajouter une table liée",
    "Ajouter un référentiel (liste de valeurs)",
  ]);
  await item("Ajouter une table").click();
  await shows(page, "Nouvel objet");

  // A list that no field has yet, beside the object, then its values.
  await page.goto(`${HOME}/${copy.slug}/objets/m_tickets:ticket`);
  await expect(title).toBeVisible(SLOW);
  await page.mouse.click(x, y, RIGHT);
  await item("Ajouter un référentiel (liste de valeurs)").click();
  await shows(page, "Nouvelle liste");
  const grid = page.locator(".pg");
  await grid.getByLabel("Nom", { exact: true }).fill("Types d'action");
  await grid.getByLabel("Nom en anglais").fill("Action types");
  await grid.getByRole("button", { name: "Créer la liste" }).click();
  await shows(page, "Types d'action");
  await expect(page).toHaveURL(/m_tickets(:|%3A)ticket\/tables\/action_types$/);
  const actions = diagram.getByRole("button", { name: "Types d'action, Liste de valeurs" });
  await expect(title).toBeVisible();
  await actions.click(RIGHT);
  await expect(menu.getByRole("menuitem")).toHaveText(["Ajouter des valeurs", "Supprimer"]);
  await item("Ajouter des valeurs").click();
  await shows(page, "Nouvelle valeur");
  await grid.getByLabel("Nom", { exact: true }).fill("Appel");
  await grid.getByLabel("Nom en anglais").fill("Call");
  await grid.getByRole("button", { name: "Ajouter", exact: true }).click();
  // Ready for the next one, until it is closed.
  await expect(grid.getByText("« Appel » est ajoutée.")).toBeVisible();
  await expect(grid.getByLabel("Nom", { exact: true })).toHaveValue("");
  await grid.getByRole("button", { name: "Fermer" }).click();
  await expect(grid.getByRole("button", { name: /^Appel/ })).toBeVisible();

  // The object itself, with all that goes with it.
  await page.goto(`${HOME}/${copy.slug}/objets/m_tickets:ticket`);
  await title.click(RIGHT);
  await item("Supprimer").click();
  const removal = page.getByRole("dialog", { name: /Ticket/ });
  await removal.getByRole("button", { name: "Supprimer", exact: true }).click();
  await expect(page.getByText("Ce module n'a pas encore d'objet.")).toBeVisible(SLOW);

  // An object of the CRM: it cannot be deleted.
  await page.goto(`${HOME}/${copy.slug}/objets/account`);
  await diagram.getByRole("button", { name: "Comptes, Objet" }).click(RIGHT);
  await expect(menu.getByRole("menuitem")).toHaveText([
    "Voir les fiches",
    "Ajouter un champ",
    "Ajouter une table liée",
    "Ajouter une spécialisation",
    "Nouvelle règle de dédoublonnage",
  ]);
  await expect(menu).toContainText("Fourni par le CRM");
  await item("Voir les fiches").click();
  await expect(page).toHaveURL(/\/comptes$/);
});
