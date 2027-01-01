import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { postal, type Site, sms, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3148";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;

test.beforeAll(async () => {
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("workflow_services", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  site.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });

test("entering a step sends a text, called again if the site does not answer", async ({
  browser,
}) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const { claire, copy } = all;
  await postal(all, site);
  const sending = await claire<{ id: string }>(copy.id, "POST", "/services", sms());
  await claire(copy.id, "PUT", `/services/${sending.id}/live`, { live: true });
  const module = {
    key: "support",
    labels: labels("Support"),
    descriptions: {},
    needs: ["base", "postal"],
  };
  await claire(copy.id, "POST", "/schemas/modules", module);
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

  // The service of the module is with those of the CRM.
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/nos-modules/support`);
  const its = await opened(page, "Workflows");
  await its.getByRole("link", { name: "Installation", exact: true }).click(SLOW);
  await listed(page);
  const running = page.getByRole("list", { name: "Étapes" }).getByRole("button", { name: /^En cours/ });
  await running.click(SLOW);
  await button(page, "+ Ajouter une action").click();
  const offer = gridOf(page).getByRole("button", { name: /^Envoyer un SMS/ });
  await expect(offer).toContainText("Proposé par le module « Adresses postales »", SLOW);
  await offer.click();
  await expect(gridOf(page)).toContainText("Le CRM l'appelle en dernier, une fois le passage enregistré.");
  const filled = page.getByRole("region", { name: "Ce que l'action remplit" });
  const number = filled.getByRole("group", { name: "Numéro", exact: true });
  await expect(number).toContainText("Rien ne sera envoyé pour ce champ.");
  await number.getByLabel("D'où vient sa valeur").selectOption("Valeur fixe");
  await number.getByLabel("Valeur", { exact: true }).fill("0601020304");
  const message = filled.getByRole("group", { name: "Message", exact: true });
  await message.getByLabel("D'où vient sa valeur").selectOption("Copiée d'une fiche");
  await message.getByLabel("Champ à copier").selectOption("Nom");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await page.reload();
  await listed(page);
  await expect(running).toContainText("1. Envoyer un SMS", SLOW);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Installation" });

  // The site is broken: the account stays where it goes, and says why.
  site.state.mood = "broken";
  const account = { name: "ACME", status: "customer" };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", account);
  const hugo = await pageOf(browser, seller);
  hugo.on("pageerror", (error) => failures.push(error.message));
  await hugo.goto(`${recette}/comptes/${id}`);
  const card = hugo.getByRole("region", { name: "Installation", exact: true });
  await card.getByRole("button", { name: "Lancer", exact: true }).click(SLOW);
  await expect(card.locator("[aria-current=step]")).toHaveText("En cours");
  const failed = hugo.getByRole("region", { name: "L'appel de « Envoyer un SMS » a échoué" });
  await expect(failed).toContainText("503", SLOW);
  await expect(failed).toContainText("Installation · en entrant dans « En cours »");
  await expect(failed).toContainText(/La fiche a bien changé d'étape\. Prochain essai automatique\s: /);
  await expect(hugo.getByText("n'a pas pu appeler le service « Envoyer un SMS »")).toBeVisible();

  // It answers again: someone asks for it, or the CRM does it alone.
  site.state.mood = "well";
  const before = site.state.calls.length;
  await failed.getByRole("button", { name: "Réessayer" }).click();
  await expect(failed).toHaveCount(0, SLOW);
  await expect(hugo.getByText("a appelé le service « Envoyer un SMS »")).toBeVisible();
  expect(site.state.calls.slice(before)).toEqual(['POST /sms {"text":"ACME","to":"0601020304"}']);
  await expect(card.locator("[aria-current=step]")).toHaveText("En cours");
  expect(failures).toEqual([]);
});
