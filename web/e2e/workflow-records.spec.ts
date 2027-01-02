import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3144";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let all: Awaited<ReturnType<typeof norelia>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_records", ADDRESS, {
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
const TICKET = "m_support:ticket";
const TICKETS = "/records/support/ticket";

const gridOf = (page: Page) => page.locator(".pg");
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const steps = (page: Page) => page.getByRole("list", { name: "Étapes" });

test("a workflow waits for its tickets, then goes on", async ({ browser }) => {
  test.setTimeout(300_000);
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  const object = { key: "ticket", labels: labels("Ticket"), plurals: labels("Tickets") };
  await claire(copy.id, "POST", "/schemas/modules/support/objects", object);
  const { id: schema } = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/m_support.ticket");
  for (const [key, type, label] of [
    ["closed", "boolean", "Clôturé"],
    ["cost", "number", "Coût"],
  ]) {
    await claire(copy.id, "POST", `/schemas/${schema}/fields`, { key, type, labels: labels(label!) });
  }
  const is = { type: "field", field: "extended.closed", is: "is", value: true };
  await claire(copy.id, "POST", "/guards", {
    key: "closed",
    labels: labels("Est clôturé"),
    object: TICKET,
    definition: { matching: "all", conditions: [is] },
  });
  const action = (name: string, rank: number) => ({
    key: `action_${rank + 1}`,
    service: "crm:create_record",
    context: { object: TICKET },
    values: { name: { mode: "constant", value: name } },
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
          key: "running",
          labels: labels("En cours"),
          actions: ["Livrer la tireuse", "Brancher la tireuse", "Former l'équipe"].map(action),
          transitions: [{ button: { labels: labels("Clôturer") }, to: "check" }],
        },
        {
          key: "check",
          labels: labels("Contrôle"),
          transitions: [{ button: { labels: labels("Forcer") }, to: "done" }],
        },
        { key: "done", labels: labels("Clôturé"), transitions: [] },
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

  // The button waits for all of the tickets. What lacks is told where it is.
  await steps(page).getByRole("button", { name: /^Bouton « Clôturer »/ }).click(SLOW);
  await typed(page, "Fiches du workflow à attendre").selectOption("Ticket");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(typed(page, "Remplissent")).toHaveAccessibleDescription(/À remplir\./);
  await typed(page, "Remplissent").selectOption("Est clôturé");
  await expect(
    steps(page).getByRole("button", {
      name: /une fois les fiches prêtes \(Ticket\s: toutes «\sEst clôturé\s»\)/,
    }),
  ).toBeVisible();

  // The next step goes on by itself, once enough was spent.
  await steps(page).getByRole("button", { name: /^Bouton « Forcer »/ }).click();
  await typed(page, "Ce qui arrive").selectOption("Les fiches sont prêtes");
  await typed(page, "Fiches du workflow à attendre").selectOption("Ticket");
  await typed(page, "Combien").selectOption("Peu importe : seul le total compte");
  await typed(page, "Total du champ (facultatif)").selectOption("Coût");
  await typed(page, "Valeur à comparer").fill("1000");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await page.reload();
  await listed(page);
  await expect(
    steps(page).getByRole("button", { name: /total de « Coût » au moins 1/ }),
  ).toBeVisible(SLOW);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Installation" });

  // Two of the three tickets are closed: the third one is named.
  const account = { name: "ACME", status: "customer", extended: {} };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", account);
  await page.goto(`${recette}/comptes/${id}`);
  const card = page.getByRole("region", { name: "Installation", exact: true });
  const waits = card.getByRole("region", { name: "Tickets de ce workflow" });
  await expect(waits.getByRole("listitem")).toHaveCount(3, SLOW);

  // Without any of them, « all » is not enough: it says so. They count again once restored.
  const made = await claire<{ items: { id: string }[] }>(copy.id, "GET", TICKETS);
  const each = async (how: string) => {
    for (const one of made.items) await claire(copy.id, "POST", `${TICKETS}/${one.id}/${how}`);
  };
  await each("archive");
  await expect(waits).toContainText("Aucune fiche pour l'instant. Il en faut au moins une", SLOW);
  const close = card.getByRole("button", { name: "Clôturer", exact: true });
  await each("restore");
  await expect(waits.getByRole("listitem")).toHaveCount(3, SLOW);

  const change = async (name: string, extended: object) => {
    const { items } = await claire<{ items: { id: string; name: string }[] }>(copy.id, "GET", TICKETS);
    const ticket = items.find((one) => one.name === name)!;
    type Whole = { version: number; assigned_user_id: string | null; extended: object };
    const path = `${TICKETS}/${ticket.id}`;
    const { version, assigned_user_id, ...before } = await claire<Whole>(copy.id, "GET", path);
    const record = { name, assigned_user_id, extended: { ...before.extended, ...extended } };
    await claire(copy.id, "PUT", path, { version, record });
  };
  await change("Livrer la tireuse", { closed: true });
  await change("Former l'équipe", { closed: true });
  await expect(waits).toContainText(
    "2 sur 3 remplissent « Est clôturé ». Il les faut toutes.",
    SLOW,
  );
  await expect(waits.getByRole("listitem").filter({ hasText: "Pas encore" })).toHaveText(
    /^Brancher la tireuse/,
  );
  // What is expected is looked at when someone clicks: the record stays where it is.
  await close.click();
  await expect(card.getByRole("alert")).toHaveText(
    "Aucun cas n'est rempli : la fiche reste à son étape.",
    SLOW,
  );
  await expect(card.locator("[aria-current=step]")).toHaveText("En cours");

  // Hugo knows how many there are, not which ones.
  const hugo = await pageOf(browser, seller);
  await hugo.goto(`${recette}/comptes/${id}`);
  const his = hugo.getByRole("region", { name: "Tickets de ce workflow" });
  await expect(his).toContainText("3 fiches que vous ne voyez pas.", SLOW);
  await expect(his).toContainText("2 sur 3");
  await expect(his).not.toContainText("tireuse");
  await expect(his.getByRole("link")).toHaveCount(0);

  // One more, made from there with the keyboard: it counts too.
  await waits.getByRole("link", { name: "Ajouter une fiche « Ticket »" }).press("Enter");
  await expect(page.getByText("comptera parmi celles du workflow")).toBeVisible(SLOW);
  await page.getByLabel(/^Nom/).fill("Rappeler le client");
  await page.getByLabel(/^Nom/).press("Enter");
  await expect(waits).toContainText("2 sur 4", SLOW);
  await expect(page.getByText("a ajouté une fiche au workflow « Installation »")).toBeVisible(SLOW);

  // The last ones are closed elsewhere: the button now goes on, without reading the page again.
  await change("Brancher la tireuse", { closed: true, cost: 600 });
  await change("Rappeler le client", { closed: true });
  await expect(waits).toContainText("4 sur 4", SLOW);
  await close.click();
  await expect(card.locator("[aria-current=step]")).toHaveText("Contrôle", SLOW);
  await expect(waits).toContainText("Total de « Coût » : 600. Il doit être au moins 1");
  await expect(his).toContainText("Il n'est pas affiché", SLOW);

  // Enough was spent: the record goes on by itself.
  await change("Rappeler le client", { cost: 400 });
  await expect(card.locator("[aria-current=step]")).toHaveText("Clôturé", SLOW);
  await expect(page.getByText("Fiches du workflow prêtes : Ticket")).toBeVisible(SLOW);
  expect(failures).toEqual([]);
});
