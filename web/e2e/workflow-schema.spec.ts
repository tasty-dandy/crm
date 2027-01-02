import type { Locator, Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { sales } from "./installation.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3202";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_schema", ADDRESS, {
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

const labels = (fr: string) => ({ fr, en: fr });
const button = (text: string, to: string) => ({ button: { labels: labels(text) }, to });
const gridOf = (page: Page) => page.locator(".pg");
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const schema = (page: Page) => page.getByRole("region", { name: "Schéma du workflow « Installation »" });
const box = (page: Page, name: string) =>
  schema(page).locator(".react-flow__node").getByRole("button", { name: new RegExp(`^${name}`) });
const arrow = (page: Page, name: string) => schema(page).getByRole("button", { name, exact: true });
const asked = (page: Page) => page.getByRole("dialog");
const save = async (page: Page) => {
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
};
const shot = (page: Page, name: string) =>
  process.env["SHOTS"]
    ? page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true })
    : Promise.resolve();

/** From the edge of a box to the middle of another one, or elsewhere. */
async function pull(page: Page, from: string, to: Locator | { x: number; y: number }) {
  const shape = box(page, from).locator("..");
  await box(page, from).click();
  const dot = (await shape.locator(".schema-dot.shown").nth(1).boundingBox())!;
  let end: { x: number; y: number };
  if ("x" in to) end = to;
  else {
    const place = (await to.boundingBox())!;
    end = { x: place.x + place.width / 2, y: place.y + place.height / 2 };
  }
  await page.mouse.move(dot.x + dot.width / 2, dot.y + dot.height / 2);
  await page.mouse.down();
  await page.mouse.move(end.x + 30, end.y + 15, { steps: 6 });
  await page.mouse.move(end.x, end.y, { steps: 6 });
  await page.mouse.up();
}

test("a workflow is read and set as boxes and arrows", async ({ browser }) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const { claire, copy } = all;
  await sales(all);
  // With the same key, they are two ways out of a single button.
  const close = { key: "close", labels: labels("Clôturer") };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/workflows/sales", {
    key: "installation",
    labels: labels("Installation"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        {
          key: "running",
          labels: labels("En cours"),
          transitions: [
            { button: close, guard: "grand_compte", to: "solved" },
            { button: close, to: "waiting" },
          ],
        },
        {
          key: "waiting",
          labels: labels("En attente"),
          transitions: [button("Reprendre", "running")],
          expiration: { after: { amount: 15, unit: "day" }, to: "closed" },
        },
        { key: "solved", labels: labels("Résolu"), transitions: [button("Rouvrir", "running")] },
        { key: "closed", labels: labels("Clos"), transitions: [] },
      ],
    },
  });
  const saved = async () => {
    const [one] = await claire<{ version: number; places: Record<string, unknown> }[]>(copy.id, "GET", "/workflows");
    return one!;
  };
  const page = await pageOf(browser, all.token);
  await page.setViewportSize({ width: 1700, height: 1000 });
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const address = `${HOME}/${copy.slug}/objets/workflows/${id}`;
  await page.goto(address);

  // It opens as a schema, with an arrow for each place where something leads.
  await expect(schema(page)).toBeVisible(SLOW);
  await expect(schema(page).locator(".schema-label")).toHaveCount(5);
  await expect(schema(page).locator(".schema-label.expires")).toHaveText("expire après 15 jours");
  await expect(box(page, "Départ : Compte · Création")).toBeVisible();
  const solving = arrow(page, "En cours, Bouton « Clôturer », si « Grand compte », vers Résolu");
  const other = arrow(page, "En cours, Bouton « Clôturer », sinon, vers En attente");
  await shot(page, "schema-ouvert");
  // Both ways out of what happens are told apart from the rest.
  await solving.click();
  await expect(solving).toHaveAttribute("aria-pressed", "true");
  await expect(other).toHaveAttribute("aria-pressed", "true");
  await expect(typed(page, "Texte du bouton")).toHaveValue("Clôturer");
  await shot(page, "schema-evenement");
  // The list shows the same one.
  await page.getByRole("button", { name: "Liste", exact: true }).click();
  const steps = page.getByRole("list", { name: "Étapes" });
  await expect(steps.getByRole("button", { name: /^Bouton « Clôturer »/ })).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Schéma", exact: true }).click();
  await expect(solving).toHaveAttribute("aria-pressed", "true");

  // An arrow that is let go in the void, or that someone gives up, changes nothing.
  const frame = (await schema(page).boundingBox())!;
  await pull(page, "En cours", { x: frame.x + 40, y: frame.y + frame.height - 90 });
  await expect(asked(page)).toHaveCount(0);
  await pull(page, "En cours", box(page, "Clos"));
  await expect(asked(page)).toContainText("De « En cours » à « Clos »");
  await expect(asked(page).getByRole("radio")).toHaveCount(2);
  await shot(page, "schema-fleche");
  await asked(page).getByRole("button", { name: "Annuler" }).click();
  await expect(schema(page).locator(".schema-label")).toHaveCount(5);
  await expect(page.getByRole("button", { name: "Enregistré", exact: true })).toBeVisible();

  // Something else that can happen.
  const event = (name: string) => asked(page).getByRole("treeitem", { name, exact: true });
  const looked = asked(page).getByRole("combobox", { name: "Choisir l'évènement" });
  await pull(page, "En cours", box(page, "Clos"));
  // Nothing is chosen: it says so. A button is for the pages.
  await asked(page).getByRole("button", { name: "Ajouter la flèche" }).click();
  await expect(asked(page)).toContainText("Choisissez un évènement.");
  await expect(looked).toHaveAttribute("aria-invalid", "true");
  await expect(asked(page).getByRole("checkbox")).toHaveCount(0);
  await looked.click();
  await event("Archivage").click();
  await asked(page).getByRole("button", { name: "Ajouter la flèche" }).click();
  await expect(arrow(page, "En cours, Compte · Archivage, toujours, vers Clos")).toBeVisible();

  // The same one again: one of the two arrows needs a guard, and is tried before the other.
  const again = async () => {
    await pull(page, "En cours", box(page, "En attente"));
    await looked.click();
    await asked(page).getByRole("treeitem", { name: "Archivage Déjà là" }).click(SLOW);
    await expect(asked(page)).toContainText("« Compte · Archivage » mène déjà à « Clos »");
  };
  const adds = asked(page).getByRole("button", { name: "Ajouter la flèche" });
  await again();
  await adds.click();
  await expect(asked(page)).toContainText("Choisissez un guard : sans lui");
  await shot(page, "schema-deux-fleches");
  await asked(page).getByLabel("Guard", { exact: true }).selectOption("Grand compte");
  await expect(asked(page)).toContainText("S'il n'est pas rempli, la fiche va à « Clos »");
  await adds.click();
  await expect(arrow(page, "En cours, Compte · Archivage, si « Grand compte », vers En attente")).toBeVisible();
  await expect(arrow(page, "En cours, Compte · Archivage, sinon, vers Clos")).toBeVisible();
  await expect(gridOf(page).getByRole("button", { name: "1. Guard" })).toBeVisible();
  await shot(page, "schema-deux-fleches-ajoutees");
  await page.keyboard.press("Control+z");
  // The guard can be for the one that was there.
  await again();
  await asked(page).getByRole("radio", { name: "Celle qui est là, vers « Clos »" }).check();
  await asked(page).getByLabel("Guard", { exact: true }).selectOption("Grand compte");
  await adds.click();
  await expect(arrow(page, "En cours, Compte · Archivage, si « Grand compte », vers Clos")).toBeVisible();
  await expect(arrow(page, "En cours, Compte · Archivage, sinon, vers En attente")).toBeVisible();
  await page.keyboard.press("Control+z");
  // Whoever leaves to make the guard finds the arrow when they come back.
  await again();
  await asked(page).getByRole("button", { name: "Nouveau guard" }).click();
  await expect(page).toHaveURL(/guards/);
  await page.goBack();
  const waiting = arrow(page, "En cours, Compte · Archivage, guard à choisir, vers En attente");
  await expect(waiting).toBeVisible(SLOW);
  await page.keyboard.press("Control+z");
  await expect(waiting).toHaveCount(0);
  await expect(arrow(page, "En cours, Compte · Archivage, toujours, vers Clos")).toBeVisible();

  // To the same step: what happens there can, the time cannot.
  await pull(page, "Résolu", box(page, "Résolu"));
  await expect(asked(page)).toContainText("De « Résolu » à « Résolu »");
  await expect(asked(page).getByRole("radio", { name: "L'étape expire" })).toHaveCount(0);
  // The tree only unfolds when it is asked for.
  await expect(asked(page).getByRole("tree")).toHaveCount(0);
  await looked.click();
  await event("Modification").click();
  await expect(asked(page).getByRole("tree")).toHaveCount(0);
  await expect(looked).toHaveValue("Compte · Modification");
  await asked(page).getByRole("button", { name: "Ajouter la flèche" }).click();
  await expect(schema(page).getByRole("button", { name: /^Résolu, .*vers Résolu$/ })).toBeVisible();
  await shot(page, "schema-meme-etape");
  // The time, for a step that has none.
  await pull(page, "Résolu", box(page, "Clos"));
  await asked(page).getByRole("radio", { name: "L'étape expire" }).check();
  await asked(page).getByRole("button", { name: "Ajouter la flèche" }).click();
  await expect(schema(page).locator(".schema-label.expires")).toHaveCount(2);
  // Something else, chosen there too.
  await pull(page, "Clos", box(page, "En cours"));
  await shot(page, "schema-arbre-ferme");
  await looked.click();
  // What is about the record is open. A folder opens and closes.
  await expect(event("Archivage")).toBeVisible();
  await event("Compte").click();
  await expect(event("Archivage")).toHaveCount(0);
  await shot(page, "schema-arbre");
  // Escape and a click elsewhere only fold it.
  await page.keyboard.press("Escape");
  await expect(asked(page).getByRole("tree")).toHaveCount(0);
  await expect(asked(page)).toBeVisible();
  await looked.click();
  await asked(page).getByRole("heading").click();
  await expect(asked(page).getByRole("tree")).toHaveCount(0);
  await looked.fill("compte modif");
  await expect(event("Création")).toHaveCount(0);
  await looked.press("Enter");
  await expect(asked(page)).toBeVisible();
  await event("Modification").click();
  await expect(asked(page).getByRole("tree")).toHaveCount(0);
  await expect(looked).toHaveValue("Compte · Modification");
  await shot(page, "schema-autre-evenement");
  await asked(page).getByRole("button", { name: "Ajouter la flèche" }).click();
  const updated = arrow(page, "Clos, Compte · Modification, toujours, vers En cours");
  await expect(updated).toHaveAttribute("aria-pressed", "true");

  // An arrow goes with a key, or with the cross beside it.
  await pull(page, "Clos", box(page, "En attente"));
  // With the keyboard only.
  await looked.focus();
  await page.keyboard.type("archiv");
  for (const key of ["ArrowDown", "End", "Enter"]) await page.keyboard.press(key);
  await expect(looked).toHaveValue("Compte · Archivage");
  await expect(looked).toBeFocused();
  await asked(page).getByRole("button", { name: "Ajouter la flèche" }).click();
  const archived = arrow(page, "Clos, Compte · Archivage, toujours, vers En attente");
  await archived.click();
  await shot(page, "schema-supprimer");
  await page.keyboard.press("Delete");
  await expect(archived).toHaveCount(0);
  await expect(updated).toBeVisible();
  await expect(box(page, "Clos")).toBeFocused();
  // On the step itself, the key asks first, as a right click does.
  const asksFirst = async () => {
    await expect(asked(page)).toContainText("Supprimer « Clos » ?");
    await asked(page).getByRole("button", { name: "Annuler" }).click();
    await expect(updated).toBeVisible();
  };
  for (const key of ["Delete", "Backspace"]) {
    await box(page, "Clos").focus();
    await page.keyboard.press(key);
    await asksFirst();
  }
  const menu = page.getByRole("menu");
  await box(page, "Clos").click({ button: "right" });
  await shot(page, "schema-menu-etape");
  await menu.getByRole("menuitem", { name: "Supprimer l'étape" }).click();
  await asksFirst();
  // The first one stays, and the menu says why.
  await box(page, "En cours").click({ button: "right" });
  await expect(menu).toContainText("cette étape ne se supprime pas");
  await expect(menu.getByRole("menuitem")).toHaveAttribute("aria-disabled", "true");
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);

  // A right click on the background adds a step there.
  const pane = (await schema(page).locator(".react-flow__pane").boundingBox())!;
  const spot = { x: pane.x + 110, y: pane.y + pane.height - 50 };
  await page.mouse.click(spot.x, spot.y, { button: "right" });
  await shot(page, "schema-menu-fond");
  await menu.getByRole("menuitem", { name: "Ajouter une étape" }).click();
  await typed(page, "Nom").fill("Archives");
  await typed(page, "Nom en anglais").fill("Archives");
  await gridOf(page).getByRole("button", { name: "Ajouter l'étape" }).click();
  await expect(box(page, "Archives")).toBeVisible();
  await shot(page, "schema-etape-ajoutee");
  // Empty as it is, deleting it is asked too. Nothing has the focus after a click beside it.
  await box(page, "Archives").click();
  await page.evaluate(() => (document.activeElement as HTMLElement).blur());
  await page.keyboard.press("Delete");
  await asked(page).getByRole("button", { name: "Supprimer l'étape" }).click();
  await expect(box(page, "Archives")).toHaveCount(0);

  // Each change is undone, the last one first, then put back. A name is a single one.
  await page.keyboard.press("Control+z");
  await expect(box(page, "Archives")).toHaveAttribute("aria-pressed", "true");
  await typed(page, "Nom").press("End");
  await typed(page, "Nom").pressSequentially(" mortes");
  await expect(box(page, "Archives mortes")).toBeVisible();
  await page.keyboard.press("Meta+z");
  await expect(typed(page, "Nom")).toHaveValue("Archives");
  await page.keyboard.press("Meta+r");
  await expect(box(page, "Archives mortes")).toBeVisible();
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+z");
  await expect(box(page, "Archives")).toHaveCount(0);
  // Nothing more to put back after that, and the page is not read again.
  await page.keyboard.press("Control+r");
  await expect(box(page, "Archives")).toBeVisible();
  await page.keyboard.press("Control+r");
  await page.keyboard.press("Control+r");
  await expect(box(page, "Archives mortes")).toBeVisible();
  for (let times = 0; times < 2; times++) await page.keyboard.press("Control+z");
  await expect(box(page, "Archives")).toHaveCount(0);
  await pull(page, "Clos", box(page, "En attente"));
  await asked(page).getByRole("radio", { name: "L'étape expire" }).check();
  await asked(page).getByRole("button", { name: "Ajouter la flèche" }).click();
  const expiring = arrow(page, "Clos, expire après 1 jour, vers En attente");
  await expect(expiring).toHaveAttribute("aria-pressed", "true");
  await schema(page).getByRole("button", { name: /^Supprimer la flèche : Clos, expire/ }).click();
  await expect(expiring).toHaveCount(0);
  await expect(typed(page, "Cette étape expire après")).toHaveValue("");

  // An event that does not exist yet is made on the way: the arrow is there on the way back.
  const makingOne = async (name: string) => {
    await pull(page, "Clos", box(page, "En attente"));
    await looked.click();
    await looked.fill(name);
    await shot(page, "schema-arbre-cherche");
    await asked(page).getByRole("button", { name: name ? `Créer « ${name} »` : "Créer un évènement" }).click();
    await expect(page.getByRole("heading", { name: "Nouvel évènement", level: 2 })).toBeVisible();
  };
  await makingOne("");
  await page.getByRole("link", { name: "Annuler" }).click();
  await expect(updated).toBeVisible();
  await makingOne("Pièce reçue");
  await expect(page.getByRole("textbox", { name: "Nom", exact: true })).toHaveValue("Pièce reçue");
  await page.getByRole("textbox", { name: "Nom en anglais" }).fill("Part received");
  // The workflow that asked for it is chosen already.
  await expect(page.getByText(/^[a-z_]+\.[a-z_]+\.part_received$/)).toBeVisible();
  await page.getByRole("button", { name: "Créer et revenir" }).click();
  const received = arrow(page, "Clos, Ventes · Pièce reçue, toujours, vers En attente");
  await expect(received).toHaveAttribute("aria-pressed", "true");
  await received.focus();
  await page.keyboard.press("Backspace");
  await expect(received).toHaveCount(0);
  await expect(updated).toBeVisible();

  // A step that nothing leads to says so, and loses nothing when it goes.
  const adding = async () => {
    await page.getByRole("button", { name: "Ajouter une étape" }).click();
    await typed(page, "Nom").fill("Contrôle");
    await typed(page, "Nom en anglais").fill("Check");
    await gridOf(page).getByRole("button", { name: "Ajouter l'étape", exact: true }).click();
  };
  const remove = gridOf(page).getByRole("button", { name: "Supprimer l'étape", exact: true });
  await adding();
  await expect(box(page, "Contrôle")).toHaveClass(/alone/);
  await expect(box(page, "Contrôle")).toContainText("Rien n'y mène");
  await shot(page, "schema-seule");
  await remove.click();
  await asked(page).getByRole("button", { name: "Supprimer l'étape" }).click();
  await expect(box(page, "Contrôle")).toHaveCount(0);
  await save(page);
  await expect.poll(async () => (await saved()).version).toBe(2);

  // Moving a box keeps its place, without another version.
  await box(page, "En attente").focus();
  await page.keyboard.press("Alt+ArrowDown");
  await page.keyboard.press("Alt+ArrowDown");
  await expect(page.getByText("Cela crée la version 3 du workflow.")).toHaveCount(0);
  await save(page);
  const { version, places } = await saved();
  expect(version).toBe(2);
  expect(Object.keys(places).toSorted()).toEqual(["closed", "running", "solved", "waiting"]);
  await schema(page).getByRole("button", { name: "Ranger les cases" }).click();
  await expect(schema(page).getByRole("button", { name: "Ranger les cases" })).toBeDisabled();

  // A step goes with its arrows, once someone said yes.
  await box(page, "Clos").click();
  await remove.click();
  await expect(asked(page)).toContainText("Supprimer « Clos » ?");
  await asked(page).getByRole("button", { name: "Annuler" }).click();
  await expect(box(page, "Clos")).toBeVisible();
  await remove.click();
  await asked(page).getByRole("button", { name: "Supprimer l'étape" }).click();
  await expect(box(page, "Clos")).toHaveCount(0);
  await expect(schema(page).getByRole("button", { name: /Clos/ })).toHaveCount(0);
  await expect(page.getByRole("region", { name: "À corriger" })).toContainText("En cours, Compte · Archivage");
  await shot(page, "schema-a-corriger");

  // Without the right, it is only read.
  const ines = await pageOf(browser, await member(all, "Inès", ["accounts.read"]));
  await ines.goto(address);
  await expect(box(ines, "En cours")).toBeVisible(SLOW);
  await box(ines, "En cours").click();
  await expect(schema(ines).locator(".schema-dot.connectable")).toHaveCount(0);
  await expect(schema(ines).getByRole("button", { name: "Ranger les cases" })).toBeDisabled();

  // On a phone, the list comes first.
  await ines.setViewportSize({ width: 390, height: 800 });
  await ines.reload();
  await expect(ines.getByRole("list", { name: "Étapes" })).toBeVisible(SLOW);
  await expect(schema(ines)).toHaveCount(0);
  expect(failures).toEqual([]);
});
