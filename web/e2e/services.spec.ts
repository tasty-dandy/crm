import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { FILL, FILL_PATH, KEEP, postal, type Site, startSite } from "./site.ts";
import { opened } from "./families.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3140";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;

test.beforeAll(async () => {
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("services", ADDRESS, {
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

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
/** For whoever looks at the screens: « CRM_SHOTS=folder ». */
async function shot(page: Page, name: string) {
  const folder = process.env.CRM_SHOTS;
  if (!folder) return;
  const usual = page.viewportSize()!;
  // All of it: the page scrolls inside.
  await page.setViewportSize({ width: 1440, height: 1900 });
  await page.screenshot({ path: `${folder}/services-${name}.png` });
  await page.setViewportSize(usual);
}
const itsServices = (page: Page) => page.getByRole("navigation", { name: "Services", exact: true });

test("a service is set and tried, fills in the addresses, then fails", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  await postal(all);
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  // Whoever changes the settings sees them, and only whoever makes modules adds one.
  const hugo = await pageOf(browser, await member(all, "Hugo", ["schemas.write"]));
  await hugo.goto(`${recette}/objets/nos-modules/postal`);
  // All of them have the same base: the list tells who proposes each.
  await opened(hugo, "Services");
  await expect(itsServices(hugo).getByRole("listitem")).toHaveText(
    [
      "Attendre",
      "Base Adresse Nationale",
      "Créer une fiche",
      "Déclencher un évènement",
      "Désigner un responsable",
      "Lancer un automatisme",
      "Remplir un champ",
    ].map((name) =>
      name.startsWith("Base")
        ? `${name} Validation d'adresse (RNVP) · Proposé par le CRM`
        : `${name} Proposé par le CRM`,
    ),
    SLOW,
  );
  await expect(itsServices(hugo).getByRole("link", { name: "Nouveau service" })).toHaveCount(0);
  await hugo.close();

  // Without any contract, it offers to add one, then comes back.
  await page.goto(`${recette}/objets/nos-modules/postal`);
  await itsServices(page).getByRole("link", { name: "Nouveau service" }).click(SLOW);
  await expect(page.getByText(/^Aucun contrat n'est disponible dans ce module\./)).toBeVisible(SLOW);
  await expect(page.getByRole("button", { name: "Continuer" })).toHaveCount(0);
  await page.getByRole("form", { name: "Nouveau service" }).getByRole("link", { name: "Nouveau contrat externe" }).click();
  await page.getByLabel("Adresse du contrat").fill(`${site.state.url}/postal.yaml`, SLOW);
  await page.getByRole("button", { name: "Lire le contrat" }).click();
  await page.getByRole("button", { name: "Ajouter le contrat" }).click();
  await expect(page.getByLabel("Contrat", { exact: true })).toHaveValue("m_postal:adresses", SLOW);

  // One method, found by what it does.
  await page.getByRole("button", { name: "Continuer" }).click();
  await expect(page.getByText("Choisissez une méthode.")).toBeVisible();
  await page.getByLabel("Chercher une méthode").fill("chercher adresse");
  await expect(page.getByText("1 sur 2")).toBeVisible();
  await page.getByRole("radio", { name: /^GET \/private/ }).check();
  await expect(page.getByLabel("Objet (facultatif)")).toHaveValue("");
  await shot(page, "1-new");
  await page.getByRole("button", { name: "Continuer" }).click();

  await gridOf(page).getByLabel("Nom", { exact: true }).first().fill("Trouver une adresse", SLOW);
  await gridOf(page).getByLabel("Nom en anglais", { exact: true }).first().fill("Find an address");
  await expect(gridOf(page).getByText("find_an_address", { exact: true })).toBeVisible();
  const expected = page.getByRole("region", { name: "Ce que la méthode attend" });
  await expect(expected.getByRole("row", { name: /^q / })).toContainText("obligatoire");
  const given = page.getByRole("region", { name: "Informations à fournir" });
  await given.getByRole("button", { name: "Ajouter une information" }).click();
  await given.getByLabel("Nom", { exact: true }).fill("Texte cherché");
  await given.getByLabel("Nom en anglais").fill("Text");
  await given.getByLabel("Obligatoire").check();
  await expect(given.getByText("$.text", { exact: true })).toBeVisible();

  // What is missing is named, and nothing leaves.
  const attempt = page.getByRole("region", { name: "Essayer" });
  const call = attempt.getByRole("button", { name: "Essayer" });
  const answer = page.getByRole("region", { name: "Réponse" });
  await expect(attempt.getByText(/^Remplissez ce qui est demandé/)).toBeVisible();
  await attempt.getByLabel("Texte cherché").fill("12 quai");
  await expect(attempt.getByText("« q » est obligatoire, et le script ne le donne pas.")).toBeVisible();
  await expect(call).toHaveAttribute("aria-disabled", "true");
  const parameters = page.getByRole("textbox", { name: "Le script JSLT des paramètres" });
  // A badly written script says where.
  await parameters.fill('{ "q": $.text');
  await expect(expected.getByRole("alert")).toContainText(/Le script des paramètres est incorrect \(ligne 1/);
  await parameters.fill('{ "q": $.text }');
  await expect(attempt.getByText(`${site.state.url}/private?q=12+quai`)).toBeVisible();
  await expect(attempt.getByText("Conforme au contrat.")).toBeVisible();
  expect(site.state.calls).toEqual([]);

  // Before the first call, the contract tells what is answered.
  await expect(answer.getByRole("heading", { name: "Réponse annoncée par le contrat" })).toBeVisible();
  await expect(answer.getByText('"street"')).toBeVisible();
  const kept = page.getByRole("textbox", { name: "Ce qu'on en garde, en JSLT" });
  await kept.fill(KEEP);
  await call.click();
  await expect(attempt.getByText("La clé d'accès manque dans cet environnement.")).toBeVisible();
  await gridOf(page).getByLabel("Clé d'accès", { exact: true }).fill("a wrong one");
  await call.click();
  await expect(attempt.getByText("Le service refuse la clé d'accès.")).toBeVisible();
  await gridOf(page).getByLabel("Clé d'accès", { exact: true }).fill(site.state.key);
  await call.click();
  await expect(attempt.getByText("Le site a répondu.")).toBeVisible();
  await expect(answer.getByRole("heading", { name: "Ce que le site a répondu" })).toBeVisible();
  await expect(answer.getByRole("listitem")).toHaveText([
    "12 quai des Belges, 13001, Marseille",
    "12 quai du Port, 13002, Marseille",
  ]);
  await shot(page, "2-tried");
  await button(page, "Ajouter le service").click();
  await expect(gridOf(page).getByText(/^Le service est créé/)).toBeVisible(SLOW);
  await expect(itsServices(page).getByRole("link", { name: "Trouver une adresse" })).toBeVisible();
  // The key is never shown again.
  await expect(gridOf(page).getByText("Enregistrée", { exact: true })).toBeVisible();
  expect(await page.content()).not.toContain(site.state.key);

  // Plugged into the addresses.
  await page.goto(`${recette}/objets/account/tables/accounts.addresses`);
  await gridOf(page).getByLabel("Service", { exact: true }).selectOption("Trouver une adresse", SLOW);
  // What both services call the same stays plugged.
  const city = gridOf(page).getByLabel("Ville", { exact: true });
  await expect(city).toHaveValue("city");
  await city.selectOption("Ne reçoit rien");
  await button(page, "Enregistrer le remplissage").click();
  await expect(gridOf(page).getByText("Choisissez au moins un champ à remplir.")).toBeVisible();
  await gridOf(page).getByLabel("Rue", { exact: true }).selectOption("← street");
  await gridOf(page).getByLabel("Code postal", { exact: true }).selectOption("← postcode");
  await city.selectOption("← city");
  await button(page, "Enregistrer le remplissage").click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  // Changing it now tells where it is used, and it is not deleted.
  await page.goto(`${recette}/objets/nos-modules/postal`);
  await opened(page, "Services");
  await itsServices(page).getByRole("link", { name: "Trouver une adresse" }).click(SLOW);
  await kept.fill(KEEP.replace('"city": $.city', '"city": $.city, "town": $.city'), SLOW);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(page.getByRole("dialog", { name: "Ce service est utilisé" })).toContainText("Adresse");
  await dialog.getByRole("button", { name: "Enregistrer quand même" }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  // Nor is what the addresses receive taken away.
  await kept.fill(KEEP.replace(', "city": $.city', ""));
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Ce changement est impossible pour l'instant" })).toBeVisible();
  await dialog.getByRole("button", { name: "Fermer" }).last().click();
  await button(page, "Supprimer").click();
  await expect(dialog.getByRole("link", { name: /Adresse/ })).toBeVisible();
  await dialog.getByRole("button", { name: "Fermer" }).last().click();

  // What is found goes through the norms like what is typed.
  const refused = "Un quartier s'écrit avec 3 chiffres.";
  const { key: norm } = await claire<{ key: string }>(copy.id, "POST", "/schemas/norms", {
    labels: { fr: "Quartier" },
    pattern: "[0-9]{3}",
    example: "101",
    messages: { fr: refused },
  });
  const table = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/accounts.addresses");
  const district = { key: "district", labels: { fr: "Quartier" }, type: "text", norm };
  await claire(copy.id, "POST", `/schemas/${table.id}/fields`, district);
  await claire(copy.id, "PUT", FILL_PATH, {
    service: "m_postal:find_an_address",
    fields: [...FILL.fields, { output: "postcode", field: "extended.district" }],
  });
  const ines = await member(all, "Inès", ["accounts.read", "accounts.write"]);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Adresses" });
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", {
    name: "Aciéries Durand",
    status: "customer",
  });

  // While someone types, after a short pause.
  const seller = await pageOf(browser, ines);
  seller.on("pageerror", (error) => failures.push(error.message));
  await seller.goto(`${recette}/comptes/${id}`);
  await seller.getByRole("button", { name: "Ajouter une adresse" }).click(SLOW);
  const entry = seller.getByRole("dialog");
  const search = entry.getByLabel("Adresse", { exact: true });
  const before = site.state.calls.length;
  await search.pressSequentially("12 quai", { delay: 40 });
  const proposals = entry.getByRole("list", { name: "Propositions" });
  await expect(proposals.getByRole("button")).toHaveText([
    "12 quai des Belges13001 Marseille",
    "12 quai du Port13002 Marseille",
  ]);
  await expect(entry.getByText("Source : Trouver une adresse")).toBeVisible();
  expect(site.state.calls.slice(before)).toEqual(["GET /private?q=12+quai"]);
  await proposals.getByRole("button").last().click();
  await expect(entry.getByLabel("Ville")).toHaveValue("Marseille");
  await expect(entry.getByLabel("Code postal")).toHaveValue("13002");
  await expect(entry.getByText("Adresse reconnue.")).toBeVisible();
  await entry.getByLabel("Adresse", { exact: true }).fill("12 bis quai du Port");
  await entry.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(entry.getByText(refused)).toBeVisible();
  await entry.getByLabel("Quartier").fill("102");
  await entry.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(entry).toBeHidden(SLOW);
  await expect(seller.getByText("12 bis quai du Port").first()).toBeVisible();

  // Whatever the site does, they type by hand, and learn nothing of the reason.
  const down = "La recherche ne répond pas. Vous pouvez enregistrer l'adresse telle quelle.";
  await seller.getByRole("button", { name: "Ajouter une adresse" }).click();
  for (const mood of ["large", "other", "slow"] as const) {
    site.state.mood = mood;
    await search.fill(`5 rue ${mood}`);
    await expect(entry.getByText(down)).toBeVisible(SLOW);
  }
  site.state.mood = "nothing";
  await search.fill("5 rue inconnue");
  await entry.getByRole("button", { name: "Valider l'adresse" }).click();
  await expect(entry.getByText(/^Adresse non reconnue\./)).toBeVisible();
  site.state.mood = "well";
  site.state.key = "another key";
  await search.fill("5 rue Neuve");
  await expect(entry.getByText(down)).toBeVisible();
  await entry.getByLabel("Ville").fill("Nantes");
  await entry.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(entry).toBeHidden(SLOW);
  await expect(seller.getByText("Non vérifiée").first()).toBeVisible();
  await seller.close();

  // Whoever sets it sees the reason and since when, and gives the new key.
  await page.goto(`${recette}/objets/nos-modules/postal`);
  await opened(page, "Services");
  await itsServices(page).getByRole("link", { name: "Trouver une adresse" }).click(SLOW);
  await expect(page.getByText(/^Le service refuse la clé d'accès\. Première fois\s: /)).toBeVisible(SLOW);
  await button(page, "Changer").click();
  await gridOf(page).getByLabel("Clé d'accès", { exact: true }).fill(site.state.key);
  await button(page, "Enregistrer la clé").click();
  await expect(gridOf(page).getByText("Clé d'accès enregistrée.")).toBeVisible();
  await expect(page.getByText(/^Le service refuse la clé d'accès/)).toHaveCount(0);

  expect(failures).toEqual([]);
  await page.close();
});
