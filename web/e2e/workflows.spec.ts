import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { account, sales } from "./installation.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { listed, opened } from "./families.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3133";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflows", ADDRESS, {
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

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const shows = (page: Page, name: string) =>
  expect(gridOf(page).getByRole("heading", { name, exact: true })).toBeVisible(SLOW);
const says = (page: Page, text: string) =>
  expect(gridOf(page).getByText(text, { exact: true })).toBeVisible();
const shot = (page: Page, name: string) =>
  process.env["SHOTS"]
    ? page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true })
    : Promise.resolve();
const its = (page: Page) => page.getByRole("navigation", { name: "Workflows", exact: true });
const steps = (page: Page) => page.getByRole("list", { name: "Étapes" });
const onSaving = (page: Page) => page.getByRole("region", { name: "À l'enregistrement" });

test("a workflow is set in its module, then changed under the records that follow it", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const { claire, copy, production } = all;
  await sales(all);
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  // Its module has none yet.
  await page.goto(`${recette}/objets/nos-modules/sales`);
  await opened(page, "Workflows");
  await expect(its(page)).toContainText("Un workflow fait avancer une fiche", SLOW);
  await its(page).getByRole("link", { name: "Nouveau workflow" }).click();
  await shows(page, "Nouveau workflow");

  // What to correct is told on each field, and nothing is saved.
  const starts = page.getByRole("region", { name: "Démarre quand" });
  await button(page, "Créer le workflow").click();
  await expect(typed(page, "Nom")).toHaveAttribute("aria-invalid", "true");
  await typed(page, "Nom").fill("Installation");
  await button(page, "Créer le workflow").click();
  await expect(typed(page, "Nom en anglais")).toHaveAttribute("aria-invalid", "true");
  await typed(page, "Porte sur").selectOption("Compte");
  await typed(page, "Première étape").fill("À préparer");
  await starts.getByLabel("Évènement").selectOption({ label: "Création" });
  await starts.getByLabel("Si (facultatif)").selectOption("Client");
  await button(page, "Créer le workflow").click();
  expect(await claire<unknown[]>(copy.id, "GET", "/workflows")).toEqual([]);
  // Nobody types a key: both come from the names in English.
  await typed(page, "Nom en anglais").fill("Installation");
  await button(page, "Créer le workflow").click();
  await expect(typed(page, "Première étape en anglais")).toHaveAttribute("aria-invalid", "true");
  await typed(page, "Première étape en anglais").fill("Ready");
  await expect(gridOf(page)).toContainText("installation");
  await expect(gridOf(page)).toContainText("ready");
  await button(page, "Créer le workflow").click();
  await says(page, "Le workflow est créé. Ajoutez ses autres étapes.");
  await expect(its(page).getByRole("link", { name: "Installation" })).toBeVisible();
  await listed(page);
  await expect(steps(page)).toContainText("Départ : Compte · Création, si « Client »");

  // A second step: only its name is asked.
  await page.getByRole("button", { name: "Ajouter une étape" }).click();
  await shows(page, "Nouvelle étape");
  await typed(page, "Nom").fill("Clôturé");
  await button(page, "Ajouter l'étape").click();
  await expect(typed(page, "Nom en anglais")).toHaveAttribute("aria-invalid", "true");
  // Two steps never have the same key.
  await typed(page, "Nom en anglais").fill("Ready");
  await expect(gridOf(page)).toContainText("ready_2");
  await typed(page, "Nom en anglais").fill("Closed");
  await button(page, "Ajouter l'étape").click();
  await shows(page, "Clôturé");
  await expect(steps(page).getByText("En attente : rien n'y mène.")).toBeVisible();
  await expect(steps(page).getByText("Fin : rien ne peut arriver ici.")).toHaveCount(2);
  await expect(onSaving(page)).toContainText("Cela crée la version 2 du workflow.");

  // An event that leads nowhere, then a step that nothing leads to: each is shown.
  await steps(page).getByRole("button", { name: /^À préparer/ }).click();
  await button(page, "Ajouter ce qui peut arriver").click();
  await button(page, "Un bouton sur la fiche").click();
  await typed(page, "Texte du bouton").fill("Clôturer");
  await expect(steps(page).getByText("Il manque une étape d'arrivée.")).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(typed(page, "Aller à")).toHaveAttribute("aria-invalid", "true");
  await button(page, "Retirer cet évènement").click();
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const refused = page.getByRole("alert").filter({ hasText: "Enregistrement impossible" });
  await expect(refused).toContainText("« Clôturé »");
  await shows(page, "Clôturé");

  // The button comes back, with a condition, a question and a field.
  await steps(page).getByRole("button", { name: /^À préparer/ }).click();
  await gridOf(page).getByRole("checkbox", { name: "Effectif" }).check();
  await button(page, "Ajouter ce qui peut arriver").click();
  await button(page, "Un bouton sur la fiche").click();
  await typed(page, "Texte du bouton").fill("Clôturer");
  await page.getByRole("checkbox", { name: "Demander « Êtes-vous sûr ? »" }).check();
  await typed(page, "Si").selectOption("Grand compte");
  await typed(page, "Aller à").selectOption("Clôturé");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const sentence = typed(page, "Phrase si aucun cas n'est rempli");
  await expect(sentence).toHaveAttribute("aria-invalid", "true");
  await sentence.fill("Il faut plus de 100 personnes.");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await says(page, "Modifications enregistrées.");
  await expect(steps(page)).toContainText("Bouton « Clôturer » si « Grand compte » → Clôturé");
  await expect(steps(page)).toContainText("1 champ à remplir");

  // Two accounts follow it: they finish on the version that they started with.
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Installation" });
  for (const name of ["ACME", "Brasserie du Quai"]) {
    await claire(copy.id, "POST", "/accounts", account(name));
  }
  const followed = async () => {
    type Shown = { in_progress: { version: number; records: number }[] };
    const [one] = await claire<Shown[]>(copy.id, "GET", "/workflows");
    return one!.in_progress;
  };
  await expect.poll(followed, SLOW).toEqual([{ version: 2, records: 2 }]);
  await claire(copy.id, "POST", "/environments/batch");
  await page.goto(`${recette}/objets/workflows?module=sales`);
  const row = page.getByRole("row", { name: /^Installation/ });
  await expect(row.getByRole("cell")).toHaveText(
    ["Compte", "Compte · Création, si « Client »", "2", "2 comptes"],
    SLOW,
  );
  await row.getByRole("link", { name: "Installation" }).click();
  await listed(page);
  const other = await pageOf(browser, all.token);
  await other.goto(page.url());
  await listed(other);
  await steps(page).getByRole("button", { name: /^Clôturé/ }).click();
  await typed(page, "Nom").fill("Terminé");
  await expect(onSaving(page)).toContainText("Cela crée la version 3 du workflow.");
  await expect(onSaving(page)).toContainText("Les 2 comptes en cours finissent sur la version 2.");
  // Another person has the page open since before.
  await steps(other).getByRole("button", { name: /^Clôturé/ }).click(SLOW);
  await typed(other, "Nom").fill("Fini");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await says(page, "Modifications enregistrées.");
  await other.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const conflict = other.getByRole("dialog", {
    name: "Claire Morvan vient de changer ce workflow",
  });
  await conflict.getByRole("button", { name: "Voir sa version" }).click();
  await listed(other);
  await expect(steps(other)).toContainText("Terminé");
  await other.close();
  await steps(page).getByRole("button", { name: /^Départ/ }).click();
  await expect(gridOf(page).getByText("2 comptes sur la version 2")).toBeVisible();

  // The former version still looks at this guard.
  const guards = await claire<{ id: string; key: string }[]>(copy.id, "GET", "/guards");
  const big = guards.find(({ key }) => key === "grand_compte")!;
  await page.goto(`${recette}/objets/guards/${big.id}`);
  await page.getByLabel("Valeur", { exact: true }).fill("50", SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const asked = page.getByRole("dialog");
  await expect(asked).toContainText("Installation : 2 comptes");
  await asked.getByRole("button", { name: "Annuler" }).click();

  // Without the right, and in production, everything is read only.
  const ines = await pageOf(browser, await member(all, "Inès", ["accounts.read"]));
  const [workflow] = await claire<{ id: string }[]>(copy.id, "GET", "/workflows");
  await ines.goto(`${recette}/objets/workflows/${workflow!.id}`);
  await listed(ines);
  await expect(steps(ines)).toContainText("À préparer", SLOW);
  await expect(gridOf(ines).getByText("Lecture seule.")).toBeVisible();
  await expect(ines.getByRole("button", { name: "Enregistrer", exact: true })).toHaveCount(0);
  await expect(ines.getByRole("button", { name: "Ajouter une étape" })).toHaveCount(0);
  await ines.close();

  // Another one listens to a field that goes from a value to another.
  await page.goto(`${recette}/objets/workflows/nouveau?module=sales`);
  await typed(page, "Nom").fill("Bienvenue", SLOW);
  await typed(page, "Nom en anglais").fill("Welcome");
  await typed(page, "Porte sur").selectOption("Compte");
  await typed(page, "Première étape").fill("À accueillir");
  await typed(page, "Première étape en anglais").fill("Greet");
  await starts.getByLabel("Évènement").selectOption({ label: "Création" });
  await expect(starts.getByLabel("Quel champ change")).toHaveCount(0);
  await starts.getByLabel("Évènement").selectOption({ label: "Modification" });
  await expect(starts.getByLabel("Passe de")).toHaveCount(0);
  await starts.getByLabel("Quel champ change").selectOption("Statut");
  await starts.getByLabel("Passe de").selectOption("Prospect");
  await starts.getByLabel("à", { exact: true }).selectOption("Prospect");
  await shot(page, "workflow-passage");
  await button(page, "Créer le workflow").click();
  await expect(starts).toContainText("Choisissez une autre valeur : rien ne changerait.");
  await starts.getByLabel("à", { exact: true }).selectOption("Client");
  await button(page, "Créer le workflow").click();
  await listed(page);
  await expect(steps(page)).toContainText("Départ : Statut passe de Prospect à Client");
  // The same between two steps.
  await page.getByRole("button", { name: "Ajouter une étape" }).click();
  await typed(page, "Nom").fill("Accueilli");
  await typed(page, "Nom en anglais").fill("Greeted");
  await button(page, "Ajouter l'étape").click();
  await steps(page).getByRole("button", { name: /^À accueillir/ }).click();
  await button(page, "Ajouter ce qui peut arriver").click();
  await button(page, "Compte · Modification").click();
  await typed(page, "Aller à").selectOption("Accueilli");
  await typed(page, "Quel champ change (facultatif)").selectOption("Effectif");
  await typed(page, "à").fill("60");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await says(page, "Modifications enregistrées.");
  await expect(steps(page)).toContainText("Effectif devient 60");
  await page.reload();
  await listed(page);
  await expect(steps(page)).toContainText("Effectif devient 60", SLOW);
  await shot(page, "workflow-passage-etape");
  // The production receives it with its module, and only shows it.
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Terminé" });
  await page.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(page.getByText("Workflow : Installation").first()).toBeVisible(SLOW);
  const put = page.getByRole("button", { name: "Mettre en production", exact: true });
  await put.click();
  await expect(put).toHaveCount(0, { timeout: 60_000 });
  await page.goto(`${HOME}/${production.slug}/objets/workflows?module=sales`);
  await page.getByRole("row", { name: /^Installation/ }).getByRole("link").click(SLOW);
  await listed(page);
  await expect(steps(page)).toContainText("Terminé", SLOW);
  await expect(page.getByRole("button", { name: "Enregistrer", exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Ajouter une étape" })).toHaveCount(0);
  expect(failures).toEqual([]);
});
