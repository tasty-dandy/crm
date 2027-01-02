import type { Page } from "@playwright/test";
import { expect, nameIt, test, addIn } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { INSTALLATION, account, sales } from "./installation.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3147";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

if (process.env["SHOTS"]) {
  test.use({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 2 });
}

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("buttons", ADDRESS, {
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
const labels = (fr: string) => ({ fr });

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const region = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const shot = async (page: Page, name: string) => {
  if (!process.env["SHOTS"]) return;
  // A window only covers what is on the screen.
  const fullPage = (await page.getByRole("dialog").count()) === 0;
  await page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage });
};
const REQUEST = "Demander une installation";
const LEADS = "Rôle de Rose";

test("a button sends its event from a record, and a step keeps its own for a role", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const { claire, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await sales(all);
  const event = await inCopy<{ id: string; schema_id: string }>("POST", "/schemas/events", {
    module: "sales",
    key: "installation_requested",
    labels: labels("Installation demandée"),
  });
  for (const field of [
    { key: "wished_date", type: "date", labels: labels("Date souhaitée"), required: true },
    { key: "note", type: "text", labels: labels("Note") },
  ]) {
    await inCopy("POST", `/schemas/${event.schema_id}/fields`, field);
  }
  // Rose has a role of her own, that only reads the accounts. Inès too, without that role.
  const rose = await pageOf(browser, await member(all, "Rose", ["accounts.read"]));
  const ines = await pageOf(browser, await member(all, "Inès", ["accounts.read"]));

  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  for (const one of [page, rose, ines]) one.setDefaultTimeout(30_000);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  // It is made as the other widgets.
  await page.goto(`${recette}/objets`);
  await (await opened(page, "Widgets")).getByRole("link", { name: "Nouveau widget" }).click();
  await gridOf(page).getByRole("radio", { name: "Bouton", exact: true }).check(SLOW);
  await shot(page, "choix-du-widget");
  await button(page, "Continuer").click();
  await gridOf(page).getByRole("radio", { name: "Compte", exact: true }).check();
  await button(page, "Continuer").click();
  await button(page, "Créer le widget").click();
  await expect(typed(page, "Évènement")).toHaveAttribute("aria-invalid", "true");
  await nameIt(page, REQUEST, "Request an installation");
  await typed(page, "Évènement").selectOption("Installation demandée");

  // What it does is told, with what listens to it: nothing yet.
  const effect = region(page, "Son seul effet");
  await expect(effect).toContainText("Il déclenche l'évènement « Installation demandée ».");
  await expect(effect).toContainText("Il ne modifie rien sur la fiche.");
  await expect(effect).toContainText("Rien n'écoute cet évènement pour le moment.");

  // What the event cannot do without is asked for at first. The note is written for them.
  const values = region(page, "Ce que l'évènement transmet");
  const date = values.getByRole("group", { name: "Date souhaitée", exact: true });
  await expect(date.getByLabel("D'où vient sa valeur")).toHaveValue("ask");
  const note = values.getByRole("group", { name: "Note", exact: true });
  await note.getByLabel("D'où vient sa valeur").selectOption("Texte à composer");
  await note.getByRole("textbox", { name: "Texte", exact: true }).fill("Pour ");
  await note.getByRole("button", { name: "Insérer une information" }).click();
  await note.getByLabel("Information", { exact: true }).selectOption("record.fields.name");
  await note.getByRole("button", { name: "Insérer", exact: true }).click();

  // It waits for a guard, and says why.
  await typed(page, "Seulement si").selectOption("Client");
  await button(page, "Créer le widget").click();
  await expect(typed(page, "Sinon, afficher")).toHaveAttribute("aria-invalid", "true");
  await typed(page, "Sinon, afficher").fill("Il faut d'abord un client.");

  // It asks nothing more at first. Then its question is in the window of its fields.
  let rules = region(page, "Confirmation");
  const confirm = page.getByRole("checkbox", { name: "Demander « Êtes-vous sûr ? »" });
  await expect(confirm).not.toBeChecked();
  await expect(rules).toContainText("Ce bouton ouvre déjà une fenêtre pour ses champs");
  await confirm.check();
  await rules.getByRole("textbox", { name: "Question (facultative)" }).fill("Installer chez ");
  await rules.getByRole("button", { name: "Insérer une information" }).click();
  await rules.getByLabel("Information", { exact: true }).selectOption("record.fields.name");
  await rules.getByRole("button", { name: "Insérer", exact: true }).click();
  // Who can press it is told by the event.
  await expect(rules.getByRole("checkbox", { name: LEADS })).toHaveCount(0);
  await button(page, "Créer le widget").click();
  await expect(gridOf(page).getByRole("heading", { name: REQUEST })).toBeVisible(SLOW);
  await page.reload();
  await expect(note).toContainText("Compte · Nom", SLOW);
  await expect(confirm).toBeChecked();

  // For a while, only one role can send it.
  await page.goto(`${recette}/objets/evenements/${event.id}`);
  const leads = gridOf(page).getByRole("checkbox", { name: LEADS });
  await expect(leads).not.toBeChecked(SLOW);
  await expect(gridOf(page).getByRole("checkbox", { name: "Administrateur" })).toHaveCount(0);
  for (const given of [true, false]) {
    await leads.setChecked(given);
    await shot(page, "droits-de-l-evenement");
    await button(page, "Enregistrer").click();
    await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
    await page.reload();
    await expect(leads).toBeChecked({ checked: given, ...SLOW });
  }
  await page.goBack();

  // A workflow starts on it, with a step that only one role closes.
  const { definition, ...workflow } = INSTALLATION;
  await inCopy("POST", "/workflows/sales", {
    ...workflow,
    definition: { ...definition, starts: [{ event: "event.installation_requested" }] },
  });
  await page.reload();
  await expect(effect).toContainText("Workflow « Installation » : démarrage", SLOW);
  await shot(page, "reglage-du-bouton");
  const [{ id }] = (await inCopy<{ id: string }[]>("GET", "/workflows")) as [{ id: string }];
  await page.goto(`${recette}/objets/workflows/${id}`);
  await listed(page);
  const steps = page.getByRole("list", { name: "Étapes" });
  rules = region(page, "Confirmation et droits");
  await steps.getByRole("button", { name: /Lancer/ }).click(SLOW);
  await expect(confirm).not.toBeChecked();
  await confirm.check();
  await rules.getByRole("textbox", { name: "Question (facultative)" }).fill("Lancer chez ");
  await rules.getByRole("button", { name: "Insérer une information" }).click();
  await rules.getByLabel("Information", { exact: true }).selectOption("record.fields.name");
  await rules.getByRole("button", { name: "Insérer", exact: true }).click();
  await rules.getByRole("checkbox", { name: LEADS }).check();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await shot(page, "roles-d-un-bouton-d-etape");

  // It is placed as the others.
  await page.goto(`${recette}/personnaliser/account`);
  await page.getByRole("button", { name: "Ajouter une section" }).first().click(SLOW);
  await addIn(page, new RegExp(`^${REQUEST}`));
  await expect(page.locator(".arranged").getByText(REQUEST).first()).toBeVisible(SLOW);
  await page.locator(".arranged").getByText(REQUEST).first().click();
  await expect(typed(page, "Visible")).toHaveValue("awaited");
  await shot(page, "bouton-dans-la-disposition");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  // A role that a button names stays.
  await page.goto(`${recette}/reglages/roles`);
  await page.getByRole("link", { name: new RegExp(`^${LEADS}`) }).click(SLOW);
  await page.getByRole("button", { name: "Supprimer le rôle…" }).click();
  const deleting = page.getByRole("dialog");
  await deleting.getByRole("button", { name: "Supprimer le rôle" }).click();
  await expect(deleting).toContainText("Ces réglages utilisent ce rôle : « Installation ».");
  await shot(page, "role-utilise");

  // On a record that is not a customer, it is greyed out and says why.
  await inCopy("POST", "/environments/batch/close", { name: "Bouton" });
  const made = (name: string, status: string) =>
    inCopy<{ id: string }>("POST", "/accounts", account(name, status));
  const prospect = await made("Atelier Nord", "prospect");
  const quai = await made("Brasserie du Quai", "customer");
  const request = page.getByRole("button", { name: REQUEST, exact: true });
  await page.goto(`${recette}/comptes/${prospect.id}`);
  await expect(request).toHaveAttribute("aria-disabled", "true", SLOW);
  await expect(request).toHaveAccessibleDescription("Il faut d'abord un client.");
  await shot(page, "bouton-grise");

  // One window asks for its field, with its question. Nothing happens until it is right.
  await page.goto(`${recette}/comptes/${quai.id}`);
  await expect(request).toBeEnabled(SLOW);
  await shot(page, "bouton-sur-une-fiche");
  await request.click();
  const asked = page.getByRole("dialog", { name: REQUEST });
  await expect(asked).toContainText("Installer chez Brasserie du Quai");
  const go = asked.getByRole("button", { name: REQUEST });
  await go.click();
  await expect(asked.getByLabel(/^Date souhaitée/)).toHaveAttribute("aria-invalid", "true");
  await asked.getByRole("button", { name: "Annuler" }).click();
  await expect(asked).toHaveCount(0);
  type Told = { event: string }[];
  const sent = async () => {
    const all = await inCopy<Told>("GET", "/events?limit=100");
    return all.filter((one) => one.event === "event.installation_requested").length;
  };
  expect(await sent()).toBe(0);
  await request.click();
  await asked.getByLabel(/^Date souhaitée/).fill("2027-02-01");
  await shot(page, "fenetre-des-champs");
  // Twice in a row: once.
  await go.dblclick();
  await expect(asked).toHaveCount(0, SLOW);
  expect(await sent()).toBe(1);

  // The workflow that listens to it has started, and its history tells it.
  await expect(region(page, "Installation").first()).toContainText("À préparer", SLOW);
  await expect(page.getByText("Installation demandée").first()).toBeVisible(SLOW);
  // Nothing waits for its event any more.
  await page.reload();
  await expect(region(page, "Installation").first()).toBeVisible(SLOW);
  await expect(request).toHaveCount(0);
  await shot(page, "workflow-demarre");

  // Rose cannot change the record, but the button of the step is for her role. Inès has none.
  const address = `${recette}/comptes/${quai.id}`;
  await ines.goto(address);
  await expect(region(ines, "Installation").first()).toContainText("À préparer", SLOW);
  await expect(ines.getByRole("button", { name: "Lancer", exact: true })).toHaveCount(0);
  await expect(ines.getByRole("button", { name: REQUEST })).toHaveCount(0);
  await rose.goto(address);
  const start = rose.getByRole("button", { name: "Lancer", exact: true });
  await expect(rose.getByRole("button", { name: REQUEST })).toHaveCount(0);
  await start.click(SLOW);
  const sure = rose.getByRole("dialog", { name: "Êtes-vous sûr ?" });
  await expect(sure).toContainText("Lancer chez Brasserie du Quai");
  await shot(rose, "fenetre-de-confirmation");
  await sure.getByRole("button", { name: "Annuler" }).click();
  await expect(sure).toHaveCount(0);
  await expect(region(rose, "Installation").first()).toContainText("À préparer");
  await start.click();
  await sure.getByRole("button", { name: "Lancer" }).click();
  await expect(rose.locator(".workflow-pill[aria-current=step]")).toContainText("En cours", SLOW);
  expect(failures).toEqual([]);
});
