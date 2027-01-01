import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

test("going through an object with the mouse", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const grid = page.locator(".pg");
  await expect(page.getByLabel("Module", { exact: true }).getByRole("option")).toHaveText([
    "Module de base",
    "＋ Nouveau module",
  ]);
  await expect(diagram.getByRole("group")).toHaveCount(5);

  // A field of the CRM is only read.
  await diagram.getByRole("button", { name: "Secteur Liste", exact: true }).click();
  await expect(grid.getByText("Champ du CRM")).toBeVisible();
  await expect(grid.getByRole("textbox")).toHaveCount(0);
  await grid.getByRole("button", { name: "Comptes → Secteurs d'activité" }).click();
  await expect(grid.getByText("1 secteur d'activité au plus")).toBeVisible();
  await expect(grid.getByText("Plusieurs comptes")).toBeVisible();

  const link = diagram.getByRole("button", { name: "Adresses → Types d'adresse" });
  await expect(link).toHaveAttribute("aria-pressed", "false");
  const line = (await link.locator("path").first().boundingBox())!;
  // On the vertical part of the line.
  await page.mouse.click(line.x + line.width, line.y + line.height / 2);
  await expect(page).toHaveURL(/liaisons\/accounts\.addresses\.kind$/);
  await expect(link).toHaveAttribute("aria-pressed", "true");
  await grid.getByRole("button", { name: "Ouvrir Types d'adresse" }).click();
  await expect(grid.getByText("Liste de valeurs")).toBeVisible();

  // The links are followed from the grid too, the one of a table with itself included.
  await diagram.getByRole("button", { name: "Comptes, Objet" }).click();
  await grid.getByRole("button", { name: "Compte parent" }).click();
  await expect(page.getByRole("heading", { name: "Comptes → Comptes" })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole("heading", { name: "Comptes", exact: true })).toBeVisible();

  // What the CRM guarantees about a table.
  const standard = grid.locator(".pg-line", { hasText: "Standard" });
  await expect(standard).toContainText("Objet");
  await diagram.getByRole("button", { name: "Adresses, Table liée" }).click();
  await expect(page.getByRole("heading", { name: "Adresses", exact: true })).toBeVisible();
  await expect(standard).toContainText("Table liée");

  await page.getByRole("link", { name: "Contact", exact: true }).click();
  await expect(page.getByRole("region", { name: "Diagramme de l'objet Contact" })).toBeVisible();
  await page.goto(`/${company.slug}/objets/inconnu`);
  await expect(page.getByRole("heading", { name: "Cette page n'existe pas" })).toBeVisible();
});

test("going through an object with the keyboard", async ({ page, company }) => {
  const admin = await company.admin();
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const table = diagram.getByRole("button", { name: "Comptes, Objet" });
  await table.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(diagram.getByRole("button", { name: "Statut Choix" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Statut" })).toBeVisible();
  // The focus stays in the diagram, on what was chosen.
  await expect(diagram.getByRole("button", { name: "Statut Choix" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(diagram.getByRole("button", { name: "Contacts, Objet" })).toBeFocused();

  const link = diagram.getByRole("button", { name: "Comptes → Secteurs d'activité" });
  await link.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Comptes → Secteurs d'activité" })).toBeVisible();
  // In the grid, the focus goes to what a button opens.
  await page.getByRole("button", { name: "Ouvrir Secteurs d'activité" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Secteurs d'activité" })).toBeFocused();

  const size = diagram.getByRole("button", { name: /revenir à la taille normale/ });
  const fitted = (await size.textContent())!;
  await diagram.getByRole("button", { name: "Agrandir" }).click();
  await expect(size).not.toHaveText(fitted);
  await size.click();
  await expect(size).toHaveText(/^100\s%$/);
});

test("arranging the tables of the diagram", async ({ page, company }) => {
  const admin = await company.admin();
  await page.setViewportSize({ width: 1500, height: 900 });
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const title = (name: string) => diagram.getByRole("button", { name, exact: true });
  const NAMES = ["Comptes, Objet", "Contacts, Objet", "Adresses, Table liée"];
  const places = async () => {
    const boxes = await Promise.all(NAMES.map((name) => title(name).boundingBox()));
    return boxes.map((box) => ({ x: Math.round(box!.x), y: Math.round(box!.y) }));
  };
  const drag = async (from: { x: number; y: number }, dx: number, dy: number) => {
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    // Moves nothing yet: only tells a drag from a click.
    await page.mouse.move(from.x + 5, from.y);
    await page.mouse.move(from.x + 5 + dx, from.y + dy, { steps: 5 });
    await page.mouse.up();
  };
  /** Which tables moved, by how much. */
  const moves = async (before: { x: number; y: number }[]) =>
    (await places()).map(({ x, y }, index) => [x - before[index]!.x, y - before[index]!.y]);
  const chosen = diagram.locator(".dg-chosen");
  await expect(chosen).toHaveCount(1);
  const url = page.url();

  // Only the one dragged, although another one is chosen.
  let before = await places();
  // On a field: a table is dragged from anywhere. Too close to an edge, the diagram would move.
  const at = (index: number) => ({ x: before[index]!.x + 20, y: before[index]!.y + 60 });
  // Goes to the nearest anchor: there is one every 20 pixels.
  await drag(at(2), 53, 46);
  expect(await moves(before)).toEqual([[0, 0], [0, 0], [60, 40]]);
  expect(page.url()).toBe(url);

  // With Shift, another one goes with it, and nothing opens.
  await title(NAMES[2]!).click();
  await expect(page).toHaveURL(/addresses$/);
  await title(NAMES[1]!).click({ modifiers: ["Shift"] });
  await expect(chosen).toHaveCount(2);
  await expect(page).toHaveURL(/addresses$/);
  before = await places();
  await drag(at(1), 40, 20);
  expect(await moves(before)).toEqual([[0, 0], [40, 20], [40, 20]]);
  await title(NAMES[1]!).click({ modifiers: ["Shift"] });
  await expect(chosen).toHaveCount(1);

  // The lasso takes what it touches, and opens none of the links.
  before = await places();
  const corner = { x: before[0]!.x - 12, y: before[0]!.y + 100 };
  await drag(corner, 60, before[1]!.y + 20 - corner.y);
  await expect(chosen).toHaveCount(2);
  await expect(page).toHaveURL(/addresses$/);
  await drag(at(0), 20, 20);
  expect(await moves(before)).toEqual([[20, 20], [20, 20], [0, 0]]);

  // A click comes back to a single one.
  await title(NAMES[0]!).click();
  await expect(chosen).toHaveCount(1);
  before = await places();
  await drag(at(0), -20, 0);
  expect(await moves(before)).toEqual([[-20, 0], [0, 0], [0, 0]]);

  // The links are still tied, and the one chosen shows both of its ends.
  await expect(diagram.locator(".react-flow__edge")).toHaveCount(6);
  // Those of a table with itself too.
  for (const itself of ["Comptes → Comptes", "Secteurs d'activité → Secteurs d'activité"]) {
    await expect(diagram.getByRole("button", { name: itself })).toHaveCount(1);
  }
  await diagram.getByRole("button", { name: "Comptes → Secteurs d'activité" }).focus();
  await page.keyboard.press("Enter");
  await expect(diagram.locator(".dg-tied")).toHaveText([/^Secteur/, "Secteurs d'activité"]);

  await diagram.getByRole("button", { name: "Centrer sur la sélection" }).click();
  await expect(title("Secteurs d'activité, Liste de valeurs")).toBeInViewport({ ratio: 1 });
  await diagram.getByRole("button", { name: "Tout voir" }).click();
  for (const table of await diagram.getByRole("group").all()) {
    await expect(table).toBeInViewport({ ratio: 1 });
  }
});

test("the place of the tables is the same for everyone", async ({ page, company, browser }) => {
  const admin = await company.admin();
  await page.setViewportSize({ width: 1500, height: 900 });
  await admin.open(page, "objets");
  const NAMES = ["Comptes, Objet", "Contacts, Objet"];
  /** From one table to the other. */
  const between = async (where: Page) => {
    const boxes = await Promise.all(
      NAMES.map((name) => where.getByRole("button", { name, exact: true }).boundingBox()),
    );
    const [first, second] = boxes;
    return [Math.round(second!.x - first!.x), Math.round(second!.y - first!.y)];
  };
  const drag = async (where: Page, name: string, dx: number, dy: number) => {
    const title = where.getByRole("button", { name, exact: true });
    const { x, y } = (await title.boundingBox())!;
    const saved = where.waitForResponse((response) => response.url().includes("/layouts/account"));
    await where.mouse.move(x + 20, y + 60);
    await where.mouse.down();
    await where.mouse.move(x + 25, y + 60);
    await where.mouse.move(x + 25 + dx, y + 60 + dy, { steps: 5 });
    await where.mouse.up();
    expect((await saved).status()).toBe(204);
  };
  const tidy = page.getByRole("button", { name: "Remettre les tables en place" });
  const [x, y] = (await between(page)) as [number, number];
  await expect(tidy).toBeDisabled();
  await drag(page, NAMES[1]!, 80, 40);
  expect(await between(page)).toEqual([x + 80, y + 40]);
  await page.reload();
  await expect.poll(() => between(page)).toEqual([x + 80, y + 40]);

  // Someone else finds it there, without being able to change it for the others.
  const reader = await company.member(admin, "Awa Diallo", ["accounts.read", "contacts.read"]);
  const other = await browser.newPage({ viewport: { width: 1500, height: 900 } });
  await reader.open(other, "objets");
  await expect.poll(() => between(other)).toEqual([x + 80, y + 40]);
  const asked: string[] = [];
  other.on("request", (request) => {
    if (request.method() !== "GET") asked.push(request.url());
  });
  const title = other.getByRole("button", { name: NAMES[1]!, exact: true });
  const place = (await title.boundingBox())!;
  await other.mouse.move(place.x + 20, place.y + 60);
  await other.mouse.down();
  await other.mouse.move(place.x + 25, place.y + 60);
  await other.mouse.move(place.x + 85, place.y + 60, { steps: 5 });
  await other.mouse.up();
  expect(await between(other)).toEqual([x + 140, y + 40]);
  await other.getByRole("button", { name: "Remettre les tables en place" }).click();
  await expect.poll(() => between(other)).toEqual([x + 80, y + 40]);
  expect(asked).toEqual([]);
  // Told, not to look for them later.
  await expect(other.locator(".objects-diagram").getByRole("status")).toContainText(
    "ne seront pas gardées. Lecture seule",
  );

  // Back in their place, once confirmed.
  await tidy.click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Annuler" }).click();
  expect(await between(page)).toEqual([x + 80, y + 40]);
  await tidy.click();
  await dialog.getByRole("button", { name: "Remettre en place" }).click();
  await expect.poll(() => between(page)).toEqual([x, y]);
  await expect(tidy).toBeDisabled();
  await other.reload();
  await expect.poll(() => between(other)).toEqual([x, y]);
  await other.close();

  // What the server refuses is told, and undone.
  await page.route("**/schemas/layouts/account", (route) => route.abort());
  const box = (await page.getByRole("button", { name: NAMES[1]!, exact: true }).boundingBox())!;
  await page.mouse.move(box.x + 20, box.y + 60);
  await page.mouse.down();
  await page.mouse.move(box.x + 25, box.y + 60);
  await page.mouse.move(box.x + 95, box.y + 60, { steps: 5 });
  await page.mouse.up();
  await expect(page.locator(".objects-diagram").getByRole("alert")).toBeVisible();
  await expect.poll(() => between(page)).toEqual([x, y]);
});

test("the width of the grid is chosen, and kept", async ({ page, company }) => {
  const admin = await company.admin();
  await page.setViewportSize({ width: 1500, height: 900 });
  await admin.open(page, "objets");
  const bar = page.getByRole("separator", { name: "Largeur de la grille" });
  const width = async () => Math.round((await page.locator(".objects-grid").boundingBox())!.width);
  expect(await width()).toBe(300);
  const place = (await bar.boundingBox())!;
  await page.mouse.move(place.x + 5, 200);
  await page.mouse.down();
  await page.mouse.move(place.x - 145, 200, { steps: 5 });
  await page.mouse.up();
  await expect.poll(width).toBe(450);
  await bar.focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(width).toBe(430);
  await page.reload();
  await expect(bar).toHaveAttribute("aria-valuenow", "430");
  expect(await width()).toBe(430);
  await bar.dblclick();
  await expect.poll(width).toBe(300);

  // Hidden, it leaves its room to the diagram, and comes back as it was.
  const grid = page.locator(".objects-grid");
  const diagram = page.locator(".objects-diagram");
  const { width: before } = (await diagram.boundingBox())!;
  await page.getByRole("button", { name: "Masquer la grille" }).click();
  await expect(grid).toBeHidden();
  await expect.poll(async () => (await diagram.boundingBox())!.width).toBe(before + 300);
  await page.reload();
  await page.getByRole("button", { name: "Afficher la grille" }).click();
  await expect(grid).toBeVisible();
  expect(await width()).toBe(300);
});

test("an object opened from the list is shown whole, in the middle", async ({ page, company }) => {
  const admin = await company.admin();
  await page.setViewportSize({ width: 1500, height: 900 });
  await admin.open(page, "objets");
  const account = page.getByRole("link", { name: "Compte", exact: true });
  const diagram = page.locator(".objects-diagram");
  /** How far from the middle the tables are, from left to right. */
  const aside = async () => {
    const room = (await diagram.boundingBox())!;
    const tables = await Promise.all(
      (await diagram.getByRole("group").all()).map((table) => table.boundingBox()),
    );
    const left = Math.min(...tables.map((box) => box!.x)) - room.x;
    const right = room.x + room.width - Math.max(...tables.map((box) => box!.x + box!.width));
    return Math.abs(left - right);
  };
  await expect.poll(aside).toBeLessThan(5);
  // Lost somewhere else, then asked again, although it is already the one opened.
  await diagram.hover();
  await page.mouse.wheel(900, 700);
  await expect.poll(aside).toBeGreaterThan(500);
  await account.click();
  await expect.poll(aside).toBeLessThan(5);
  for (const table of await diagram.getByRole("group").all()) {
    await expect(table).toBeInViewport({ ratio: 1 });
  }
  // Choosing in the diagram moves nothing.
  await page.mouse.wheel(0, 60);
  const title = diagram.getByRole("button", { name: "Adresses, Table liée", exact: true });
  const place = await title.boundingBox();
  await title.click();
  await expect(page).toHaveURL(/addresses$/);
  expect(await title.boundingBox()).toEqual(place);
});

test("the menu and the list of objects are hidden, and stay so", async ({ page, company }) => {
  const admin = await company.admin();
  await page.setViewportSize({ width: 1500, height: 900 });
  await admin.open(page, "objets");
  const menu = page.getByRole("navigation", { name: "Menu principal" });
  const choices = page.getByRole("navigation", { name: "Objets", exact: true });
  const diagram = page.locator(".objects-diagram");
  const { width } = (await diagram.boundingBox())!;
  await page.getByRole("button", { name: "Masquer le menu" }).click();
  await expect(menu).toBeHidden();
  await page.getByRole("button", { name: "Masquer la liste des objets" }).click();
  await expect(choices).toBeHidden();
  await expect.poll(async () => (await diagram.boundingBox())!.width).toBe(width + 232 + 256);
  await page.reload();
  await expect(page.getByRole("button", { name: "Afficher la liste des objets" })).toBeVisible();
  await expect(menu).toBeHidden();
  await expect(choices).toBeHidden();

  // On a phone both are above the rest, and there on the page of a module.
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(menu).toBeVisible();
  await expect(choices).toBeVisible();
  await page.setViewportSize({ width: 1500, height: 900 });
  await page.getByRole("button", { name: "Afficher le menu" }).click();
  await expect(menu).toBeVisible();
  await page.getByRole("button", { name: "Afficher la liste des objets" }).click();
  await expect(choices).toBeVisible();
});

test("on a phone, the grid is below the diagram", async ({ page, company }) => {
  const admin = await company.admin();
  await page.setViewportSize({ width: 390, height: 844 });
  await admin.open(page, "objets");
  await page.getByRole("button", { name: "Statut Choix" }).click();
  await expect(page.getByRole("heading", { name: "Statut" })).toBeInViewport();
});

test("settings locked: nothing changes, and where they do is told", async ({ page, company }) => {
  const admin = await company.admin();
  await page.route("**/api/auth/access/*", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), settings_locked: true } });
  });
  await admin.open(page, "objets/account/tables/accounts.address_types");
  await expect(page.getByText("Ajoutez la valeur dans un environnement de test")).toBeVisible();
  await expect(page.getByRole("button", { name: "Ajouter une valeur" })).toHaveCount(0);
  await expect(
    page.locator(".pg").getByRole("link", { name: "Voir les environnements" }),
  ).toHaveAttribute("href", `/${company.slug}/reglages/environnements`);

  // A table still moves, for everyone: only the drawing changes.
  const note = page.locator(".objects-diagram").getByRole("status");
  await expect(note).toHaveCount(0);
  const table = page.getByRole("button", { name: "Contacts, Objet", exact: true });
  const { x, y } = (await table.boundingBox())!;
  const saved = page.waitForResponse((response) => response.url().includes("/layouts/account"));
  await page.mouse.move(x + 20, y + 15);
  await page.mouse.down();
  await page.mouse.move(x + 25, y + 15);
  await page.mouse.move(x + 65, y + 15, { steps: 5 });
  await page.mouse.up();
  expect((await saved).status()).toBe(204);
  await expect(note).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole("button", { name: "Remettre les tables en place" })).toBeEnabled();
});
