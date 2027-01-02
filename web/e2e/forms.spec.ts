import type { FrameLocator, Page } from "@playwright/test";
import { expect, psql, test } from "./company.ts";
import { DATABASE_URL } from "./environment.ts";
import { formOf, ready } from "./forms.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { layoutOf, placed, section } from "./screens.ts";
import { startEmpty } from "./server.ts";
import { opened } from "./families.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3126";
const HOME = `http://${ADDRESS}`;
// On a slow computer, the editor makes a page long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("forms", ADDRESS, {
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
const editor = (page: Page) => page.getByRole("textbox", { name: /^Code de/ });
const frameOf = (page: Page): FrameLocator => page.frameLocator(".form-frame");

const FUNNEL = `import { bar, widget } from "crm";

widget(({ rows, theme, open }) => {
  for (const row of rows) {
    bar(row.label as string, row.value as number, theme.primary).onClick(() => open(row));
  }
});
`;

test("a form is written, tried, used, then accepted for the production", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy, production } = all;
  const [durand] = await ready(all);
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  const complaints: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") complaints.push(message.text());
  });

  // Written in « Modules », with what it starts from already drawn.
  await page.goto(`${recette}/objets/nos-modules/opportunities`);
  const forms = page.getByRole("navigation", { name: "Formes avec du code", exact: true });
  await forms.getByRole("link", { name: "Nouvelle forme" }).click(SLOW);
  await expect(editor(page)).toBeVisible(SLOW);
  await expect(frameOf(page).getByText("Aciéries Durand")).toBeVisible(SLOW);
  await gridOf(page).getByLabel("Nom", { exact: true }).first().fill("Entonnoir");
  await gridOf(page).getByLabel("Nom en anglais", { exact: true }).first().fill("Funnel");
  await expect(gridOf(page).getByText("funnel", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "funnel.ts" })).toBeVisible();

  // What is wrong is told with its line, and nothing can be saved.
  await editor(page).fill(FUNNEL.replace("row.value", "row.valeur"));
  const wrong = "Ligne 5 : La place « valeur » n'existe pas. Les places sont « label » et « value ».";
  await expect(page.getByRole("alert").getByText(wrong)).toBeVisible(SLOW);
  await expect(button(page, "Créer la forme")).toHaveAttribute("aria-disabled", "true");
  await editor(page).fill(FUNNEL);
  await expect(page.getByText(wrong)).toHaveCount(0, SLOW);

  // What is not ticked is refused, and the preview tells which.
  const bar = frameOf(page).getByRole("button", { name: /Aciéries Durand/ });
  await bar.click(SLOW);
  await expect(page.getByText(/^Action refusée\s: ouvrir une fiche\. Cochez-la/)).toBeVisible();
  await gridOf(page).getByRole("checkbox", { name: "Ouvrir une fiche" }).check();
  await bar.click();
  await expect(page.getByText(/^Action autorisée\s: ouvrir une fiche/)).toBeVisible();
  await button(page, "Créer la forme").click();
  await expect(gridOf(page).getByText(/^La forme est créée/)).toBeVisible(SLOW);
  await expect(forms.getByRole("link", { name: "Entonnoir" })).toBeVisible();

  // A file replaces the code, or goes beside it. Someone is asked first.
  const scale = "export const twice = (value: number): number => value * 2;\n";
  const file = { name: "scale.ts", mimeType: "text/plain", buffer: Buffer.from(scale) };
  const input = page.locator("input[type=file]");
  await input.setInputFiles({ ...file, name: "scale.txt" });
  await expect(page.getByText("Ce n'est pas un fichier .ts, .js ou .mjs : scale.txt.")).toBeVisible();
  await input.setInputFiles(file);
  const dialog = page.getByRole("dialog", { name: "Remplacer le code de « funnel.ts » ?" });
  await dialog.getByRole("button", { name: "Ajouter « scale.ts » à côté" }).click();
  await expect(editor(page)).toContainText("twice");
  await page.getByRole("button", { name: "funnel.ts" }).click();
  await editor(page).fill(
    `import { twice } from "./scale";\n${FUNNEL.replace("row.value as number", "twice(row.value as number)")}`,
  );
  await expect(frameOf(page).getByText("624")).toBeVisible(SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  // In the list of the forms, under its module.
  await page.goto(`${recette}/objets/account`);
  const widgets = page.getByRole("navigation", { name: "Widgets", exact: true });
  await widgets.getByRole("link", { name: "Nouveau widget" }).click(SLOW);
  await page.getByRole("radio", { name: /^Entonnoir/ }).check();
  // What it looks like, with made-up data.
  await expect(frameOf(page).getByText("Rénovation du siège")).toBeVisible(SLOW);
  await button(page, "Continuer").click();
  await gridOf(page).getByRole("radio", { name: "Compte", exact: true }).check();
  await button(page, "Continuer").click();
  await gridOf(page).getByLabel("Nom", { exact: true }).fill("Effectifs");
  await gridOf(page).getByLabel("Nom en anglais", { exact: true }).fill("Staff");
  const kinds = gridOf(page).getByLabel("Forme", { exact: true });
  await expect(kinds.locator("optgroup[label=Opportunités] option")).toHaveText(["Entonnoir"]);
  await gridOf(page).getByLabel("Étiquette", { exact: true }).selectOption("Nom");
  await gridOf(page).getByLabel("Valeur", { exact: true }).selectOption("Effectif");
  await expect(frameOf(page).getByText("240")).toBeVisible(SLOW);
  await button(page, "Créer le widget").click();
  await expect(widgets.getByRole("link", { name: "Effectifs" })).toBeVisible(SLOW);

  // Another module only has it once it says that it needs this one.
  const claims = { key: "claims", labels: { fr: "Réclamations" }, descriptions: {}, needs: [] };
  await claire(copy.id, "POST", "/schemas/modules", claims);
  await claire(copy.id, "POST", "/schemas/modules/claims/objects", {
    key: "claim",
    labels: { fr: "Réclamation" },
    plurals: { fr: "Réclamations" },
  });
  await page.goto(`${recette}/objets/nos-modules/claims`);
  await widgets.getByRole("link", { name: "Nouveau widget" }).click(SLOW);
  await expect(page.getByRole("radio", { name: "Chiffre", exact: true })).toBeVisible(SLOW);
  await expect(page.getByRole("radio", { name: /^Entonnoir/ })).toHaveCount(0);
  await page.goto(`${recette}/objets/nos-modules/claims`);
  await gridOf(page).getByRole("checkbox", { name: /^Opportunités/ }).check(SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  await widgets.getByRole("link", { name: "Nouveau widget" }).click();
  await expect(page.getByRole("radio", { name: /^Entonnoir/ })).toBeVisible(SLOW);

  // A form that a widget has is not deleted, and changing its places tells which ones.
  await page.goto(`${recette}/objets/nos-modules/opportunities`);
  await opened(page, "Formes avec du code");
  await forms.getByRole("link", { name: "Entonnoir" }).click(SLOW);
  await button(page, "Supprimer").click(SLOW);
  await page.getByRole("button", { name: "Supprimer la forme" }).click();
  await expect(page.getByRole("dialog").getByRole("link", { name: "Effectifs" })).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Fermer" }).last().click();
  await gridOf(page).getByLabel("Reçoit", { exact: true }).last().selectOption("Date");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Des widgets sont concernés" })).toContainText("Effectifs");
  await page.getByRole("dialog").getByRole("button", { name: "Annuler" }).click();
  await gridOf(page).getByLabel("Reçoit", { exact: true }).last().selectOption("Nombre");

  // Placed, then used with the keyboard on a phone, by someone who only sees accounts.
  type Kept = { key: string; labels: { fr: string } }[];
  const [effectifs] = (await claire<Kept>(copy.id, "GET", "/widgets")).filter(
    ({ labels }) => labels.fr === "Effectifs",
  );
  const layout = layoutOf([section("top", "full", [placed(effectifs!.key, ["children"])])]);
  await claire(copy.id, "PUT", "/widgets/screens/account/layout", layout);
  // On a page of its module too, which starts from no record.
  type Made = { version: string; labels: object };
  const day = { key: "day", labels: { fr: "Ma journée" } };
  const made = await claire<Made>(copy.id, "POST", "/widgets/pages/opportunities", day);
  await claire(copy.id, "PUT", "/widgets/pages/opportunities/day", {
    version: made.version,
    labels: made.labels,
    in_menu: true,
    follows: null,
    roles: [],
    layout: layoutOf([
      section("top", "full", [{ ...placed(effectifs!.key, []), from: "account" }]),
    ]),
  });
  const ines = await member(all, "Inès", ["accounts.read"]);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Entonnoir" });
  const reader = await pageOf(browser, ines);
  await reader.setViewportSize({ width: 390, height: 844 });
  await reader.goto(`${recette}/comptes/${durand!.id}`);
  const forges = frameOf(reader).getByRole("button", { name: /Forges de l'Est/ });
  await expect(forges).toBeVisible(SLOW);
  await expect
    .poll(() => reader.evaluate(() => document.documentElement.scrollWidth - innerWidth))
    .toBeLessThanOrEqual(0);
  await forges.focus();
  await reader.keyboard.press("Enter");
  await expect(reader.getByRole("heading", { name: "Forges de l'Est", exact: true })).toBeVisible(SLOW);
  await reader.close();
  await page.goto(`${recette}/pages/opportunities/day`);
  await frameOf(page).getByRole("button", { name: /Atelier Martin/ }).click(SLOW);
  await expect(page.getByRole("heading", { name: "Atelier Martin", exact: true })).toBeVisible(SLOW);

  // Nothing goes to the production before an administrator accepts its code.
  await page.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(page.getByText("Le module « Opportunités » contient du code.")).toBeVisible(SLOW);
  // Everything has its name, though nothing of it is here yet.
  await expect(page.getByText(/Étiquette\s: Nom\s; Valeur\s: Effectif/)).toBeVisible();
  const put = page.getByRole("button", { name: "Mettre en production", exact: true });
  await expect(put).toHaveAttribute("aria-disabled", "true");
  await page.getByRole("button", { name: "Voir le code" }).click();
  await expect(page.getByRole("textbox", { name: "Code de funnel.ts" })).toContainText("twice");
  await page.getByRole("checkbox", { name: "J'accepte ce code et ce qu'il peut faire" }).check();
  await expect(put).not.toHaveAttribute("aria-disabled", "true");
  await put.click();
  await expect(page.getByText(/mise en production|en production/).first()).toBeVisible(SLOW);
  type Shown = { update: { ended_at: string | null; failure: string | null } | null };
  const ended = async () =>
    (await claire<Shown>(production.id, "GET", "/environments")).update?.ended_at ?? null;
  await expect.poll(ended, { timeout: 90_000 }).not.toBeNull();
  type Found = { items: { id: string; name: string }[] };
  const { items } = await claire<Found>(production.id, "GET", "/accounts");
  const parent = items.find(({ name }) => name === "Aciéries Durand")!;
  await page.goto(`${HOME}/${production.slug}/comptes/${parent.id}`);
  await expect(frameOf(page).getByText("Forges du Nord")).toBeVisible(SLOW);

  // The next version: what changes, and what more it asks for.
  await claire(copy.id, "POST", "/environments/batch");
  const [kept] = await claire<{ id: string }[]>(copy.id, "GET", "/widgets/forms");
  type Detail = { version: string; files: Record<string, string> };
  const detail = await claire<Detail>(copy.id, "GET", `/widgets/forms/${kept!.id}`);
  const next = {
    ...formOf("funnel", "Entonnoir", "", ["open", "create"]),
    files: { ...detail.files, "scale.ts": scale.replace("* 2", "* 3") },
  };
  const address = `/widgets/forms/${kept!.id}?version=${detail.version}`;
  await claire(copy.id, "PUT", address, next);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Triple" });
  await page.goto(`${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`);
  await expect(page.getByText("Nouveau : elle demande aussi à créer une fiche.")).toBeVisible(SLOW);
  await page.getByRole("button", { name: "Voir ce qui change" }).click();
  await expect(page.getByRole("textbox", { name: "Code de scale.ts" })).toContainText("* 3");
  await expect(page.getByRole("textbox", { name: "Code de funnel.ts" })).toHaveCount(0);
  await expect(put).toHaveAttribute("aria-disabled", "true");
  // Whoever changes the code in the database does not get it to run.
  const inside = (database: string) =>
    Object.assign(new URL(DATABASE_URL), { pathname: `/${database}` }).href;
  const named = `SELECT database_name FROM system.tenants WHERE id = '${production.id}'`;
  psql(
    inside(psql(inside("crm_e2e_forms"), named)),
    `ALTER TABLE widgets.forms DISABLE TRIGGER USER;
     UPDATE widgets.forms SET files = files || '{"scale.ts": "export const twice = () => 1;"}'`,
  );
  await page.goto(`${HOME}/${production.slug}/comptes/${parent.id}`);
  const stopped = page.locator(".widget", { hasText: "Effectifs" });
  await expect(stopped.getByRole("alert")).toHaveText(
    "Ce widget est arrêté : son code a changé depuis qu'il a été accepté. Prévenez un administrateur.",
    SLOW,
  );
  await expect(page.locator(".form-frame")).toHaveCount(0);

  // The rules of the page refuse nothing that the CRM does. While someone writes, the browser
  // itself tries to keep the style of what they replace, in vain.
  const refused = complaints.filter((text) => /Content Security Policy/.test(text));
  expect(refused.filter((text) => !text.startsWith("Applying inline style"))).toEqual([]);
  await page.close();
});
