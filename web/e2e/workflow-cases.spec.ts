import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { sales } from "./installation.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3195";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_cases", ADDRESS, {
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
const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const typed = (page: Page, name: string) => gridOf(page).getByLabel(name, { exact: true });
const steps = (page: Page) => page.getByRole("list", { name: "Étapes" });
const save = (page: Page) => page.getByRole("button", { name: "Enregistrer", exact: true }).click();
const shot = (page: Page, name: string) =>
  process.env["SHOTS"]
    ? page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true })
    : Promise.resolve();

test("a button leads to one step or another, and says so when it leads nowhere", async ({
  browser,
}) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const { claire, copy } = all;
  await sales(all);
  await claire(copy.id, "POST", "/workflows/sales", {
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
            { button: { labels: labels("Clôturer") }, to: "waiting" },
            { event: "account.updated", guard: "grand_compte", to: "solved" },
          ],
        },
        {
          key: "waiting",
          labels: labels("En attente"),
          transitions: [{ button: { labels: labels("Reprendre") }, to: "running" }],
        },
        { key: "solved", labels: labels("Résolu"), transitions: [] },
      ],
    },
  });
  const helper = await member(all, "Hugo", ["accounts.write", "workflows.force"]);
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/nos-modules/sales`);
  const its = await opened(page, "Workflows");
  await its.getByRole("link", { name: "Installation", exact: true }).click(SLOW);
  await listed(page);

  // The former ways out are there, each one with its only case.
  const close = steps(page).getByRole("button", { name: /^Bouton « Clôturer »/ });
  await expect(close).toContainText("toujours → En attente", SLOW);
  await expect(steps(page)).toContainText("Compte · Modification si « Grand compte » → Résolu");
  await expect(steps(page)).toContainText("Fin : rien ne peut arriver ici.");

  // One more case comes before « otherwise », and a guard is asked for.
  await close.click();
  await button(page, "Ajouter un cas").click();
  await expect(button(page, "1. Guard")).toBeVisible();
  await expect(button(page, "2. Sinon")).toBeVisible();
  await typed(page, "Aller à").first().selectOption("Résolu");
  await save(page);
  await expect(gridOf(page).getByText("Choisissez un guard : sans lui")).toBeVisible();
  await typed(page, "Guard").first().selectOption("Client");
  await expect(close).toContainText("si « Client » → Résolu sinon → En attente");
  await expect(button(page, "Plus tard, Cas 1")).toHaveAttribute("aria-disabled", "true");

  // Another one, tried first.
  await button(page, "Ajouter un cas").click();
  await typed(page, "Guard").nth(1).selectOption("Grand compte");
  await typed(page, "Aller à").nth(1).selectOption("En attente");
  await button(page, "Plus tôt, Cas 2").click();
  await expect(close).toContainText("si « Grand compte » → En attente si « Client » → Résolu sinon");
  await shot(page, "etape-cas");
  await button(page, "Retirer ce cas, Cas 1").click();
  await save(page);
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();

  // An event that is there already is opened, not added.
  await steps(page).getByRole("button", { name: /^En cours/ }).click();
  await button(page, "Ajouter ce qui peut arriver").click();
  await shot(page, "etape-ajouter");
  await gridOf(page).getByRole("button", { name: "Compte · Modification Déjà là" }).click();
  await expect(typed(page, "Aller à")).toHaveValue(/.+/);
  await expect(steps(page).getByRole("button", { name: /^Compte · Modification/ })).toHaveCount(1);
  await button(page, "Retirer cet évènement").click();

  // Without « otherwise », the button can lead nowhere: what people read then is asked for.
  await close.click();
  await button(page, "Retirer ce cas, Cas 2").click();
  await typed(page, "Phrase si aucun cas n'est rempli").fill("Ce compte n'est pas encore client.");
  await steps(page).getByRole("button", { name: /^En cours/ }).click();
  await button(page, "Ajouter ce qui peut arriver").click();
  // A button is for the pages: none is added here.
  await expect(button(page, "Un bouton sur la fiche")).toHaveCount(0);
  await button(page, "Compte · Archivage").click();
  await typed(page, "Aller à").selectOption("En attente");
  await save(page);
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Installation" });

  // On the record, the guard is looked at with the click.
  const account = { name: "ACME", status: "prospect", extended: {} };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", account);
  const hugo = await pageOf(browser, helper);
  hugo.on("pageerror", (error) => failures.push(error.message));
  await hugo.goto(`${recette}/comptes/${id}`);
  const card = hugo.getByRole("region", { name: "Installation", exact: true });
  const at = card.locator("[aria-current=step]");
  await expect(at).toHaveText("En cours", SLOW);
  await expect(card.getByText("Ce compte n'est pas encore client.")).toHaveCount(0);
  await card.getByRole("button", { name: "Clôturer", exact: true }).click();
  await expect(card.getByRole("alert")).toHaveText("Ce compte n'est pas encore client.", SLOW);
  await expect(at).toHaveText("En cours");
  await shot(hugo, "fiche-aucun-cas");

  const read = await claire<{ version: number }>(copy.id, "GET", `/accounts/${id}`);
  await claire(copy.id, "PUT", `/accounts/${id}`, {
    version: read.version,
    account: { ...account, status: "customer" },
  });
  await card.getByRole("button", { name: "Clôturer", exact: true }).click();
  await expect(at).toHaveText("Résolu", SLOW);
  await expect(hugo.getByText("Guard rempli : « Client »")).toBeVisible(SLOW);
  expect(failures).toEqual([]);
});
