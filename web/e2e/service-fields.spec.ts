import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { postal, type Site, startSite } from "./site.ts";
import { opened } from "./families.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3145";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;

test.beforeAll(async () => {
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("service_fields", ADDRESS, {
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

const { norelia, pageOf } = copiesOn(HOME, () => git);

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const itsServices = (page: Page) => page.getByRole("navigation", { name: "Services", exact: true });

test("what a service is given has a type and a norm, and each one says who proposes it", async ({
  browser,
}) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  await postal(all);
  await claire(copy.id, "POST", "/schemas/modules", {
    key: "claims",
    labels: { fr: "Réclamations" },
    descriptions: {},
    needs: ["base"],
  });
  const refused = "Un numéro s'écrit avec 10 chiffres.";
  await claire(copy.id, "POST", "/schemas/norms", {
    key: "phone",
    labels: { fr: "Téléphone" },
    pattern: "0[0-9]{9}",
    example: "0600000000",
    messages: { fr: refused },
  });
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  await page.goto(`${recette}/objets/nos-modules/postal`);
  await itsServices(page).getByRole("link", { name: "Nouveau service" }).click(SLOW);
  await expect(gridOf(page).getByRole("heading", { name: "Nouveau service" })).toBeVisible(SLOW);
  await gridOf(page).getByLabel("Nom", { exact: true }).first().fill("Prévenir", SLOW);
  await gridOf(page).getByLabel("Nom en anglais", { exact: true }).first().fill("Warn");
  const given = page.getByRole("region", { name: "1. Ce qu'on lui donne" });
  const sent = page.getByRole("region", { name: "2. Ce que le CRM envoie" });
  await sent.getByLabel("Adresse web").fill(`${site.state.url}/search`);
  await sent.getByLabel("Méthode").selectOption("POST");
  for (const [index, [name, english]] of [["Numéro", "Number"], ["Copies", "Copies"]].entries()) {
    await given.getByRole("button", { name: "Ajouter une information à fournir" }).click();
    await given.getByLabel("Nom", { exact: true }).nth(index).fill(name!);
    await given.getByLabel("Nom en anglais").nth(index).fill(english!);
    await sent.getByRole("button", { name: "Ajouter une information à envoyer" }).click();
    await sent.getByLabel("Nom attendu").nth(index).fill(english!.toLowerCase());
  }
  await given.getByLabel("Obligatoire").first().check();
  await given.getByLabel("Norme").first().selectOption("Téléphone");
  // Only a text has a norm.
  await given.getByLabel("Type").nth(1).selectOption("Nombre");
  await expect(given.getByLabel("Norme")).toHaveCount(1);

  // Refused where it was typed, before the site is called.
  const attempt = page.getByRole("region", { name: "Essayer" });
  const call = attempt.getByRole("button", { name: "Appeler" });
  const calls = site.state.calls.length;
  await call.click();
  await expect(attempt.getByLabel("Numéro")).toHaveAttribute("aria-invalid", "true");
  await attempt.getByLabel("Numéro").fill("12");
  await call.click();
  await expect(attempt.getByText(refused)).toBeVisible();
  await attempt.getByLabel("Numéro").fill("0612345678");
  await attempt.getByLabel("Copies").fill("beaucoup");
  await call.click();
  await expect(attempt.getByLabel("Copies")).toHaveAttribute("aria-invalid", "true");
  expect(site.state.calls.length).toBe(calls);
  await attempt.getByLabel("Copies").fill("2,5");
  await call.click();
  const kept = page.getByRole("region", { name: "3. Ce qu'on garde de la réponse" });
  await kept.getByRole("button", { name: /^city / }).click();
  await expect(attempt.getByText(/^Réponse reçue/)).toBeVisible();
  // A number stays one.
  expect(site.state.calls.slice(calls)).toEqual([
    'POST /search {"copies":2.5,"number":"0612345678"}',
  ]);

  // Kept as it was set, and said to be of its module.
  await button(page, "Créer le service").click();
  await expect(gridOf(page).getByText(/^Le service est créé/)).toBeVisible(SLOW);
  await page.reload();
  await expect(given.getByLabel("Norme")).toHaveValue("phone", SLOW);
  await expect(given.getByLabel("Obligatoire").first()).toBeChecked();
  await expect(given.getByLabel("Type").nth(1)).toHaveValue("number");
  // On a usual screen, each one holds on a line.
  await page.setViewportSize({ width: 1440, height: 900 });
  for (const index of [0, 1]) {
    const name = await given.getByLabel("Nom", { exact: true }).nth(index).boundingBox();
    const remove = await given.getByRole("button", { name: /^Retirer/ }).nth(index).boundingBox();
    expect(Math.abs(remove!.y - name!.y)).toBeLessThan(5);
  }
  const its = itsServices(page).getByRole("listitem");
  await expect(its.first()).toHaveText("Prévenir Proposé par le module « Adresses postales »");
  await expect(its.nth(1)).toHaveText("Attendre Proposé par le CRM");

  // Another module sees it once it says that it needs this one.
  const claims = `${recette}/objets/nos-modules/claims`;
  await page.goto(claims);
  await opened(page, "Services");
  await expect(its).toHaveCount(6, SLOW);
  await expect(itsServices(page).getByText("Prévenir")).toHaveCount(0);
  await claire(copy.id, "PUT", "/schemas/modules/claims", {
    labels: { fr: "Réclamations" },
    descriptions: {},
    needs: ["base", "postal"],
  });
  await page.goto(claims);
  await expect(its.first()).toHaveText("Prévenir Proposé par le module « Adresses postales »", SLOW);
  // Said on the page, the list follows at once.
  await gridOf(page).getByRole("checkbox", { name: /^Adresses postales/ }).uncheck(SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await opened(page, "Services");
  await expect(its).toHaveCount(6, SLOW);
  await expect(itsServices(page).getByText("Prévenir")).toHaveCount(0);
  expect(failures).toEqual([]);
  await page.close();
});
