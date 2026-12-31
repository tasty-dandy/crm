import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";
import { FILL, FILL_PATH, postal, type Site, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3130";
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
  await expect(itsServices(hugo).getByRole("listitem")).toHaveText(
    ["Créer une fiche", "Désigner un responsable", "Remplir un champ"].map(
      (name) => `${name}Proposé par le CRM`,
    ),
    SLOW,
  );
  await expect(itsServices(hugo).getByRole("link", { name: "Nouveau service" })).toHaveCount(0);
  await hugo.close();

  // What it is given, then what is sent.
  await page.goto(`${recette}/objets/nos-modules/postal`);
  await itsServices(page).getByRole("link", { name: "Nouveau service" }).click(SLOW);
  // The page of the module has a name too: this one must be there first.
  await expect(gridOf(page).getByRole("heading", { name: "Nouveau service" })).toBeVisible(SLOW);
  await gridOf(page).getByLabel("Nom", { exact: true }).first().fill("Trouver une adresse", SLOW);
  await gridOf(page).getByLabel("Nom en anglais", { exact: true }).first().fill("Find an address");
  await expect(gridOf(page).getByText("find_an_address", { exact: true })).toBeVisible();
  const given = page.getByRole("region", { name: "1. Ce qu'on lui donne" });
  await given.getByRole("button", { name: "Ajouter une information à fournir" }).click();
  await given.getByLabel("Nom", { exact: true }).fill("Texte cherché");
  await given.getByLabel("Nom en anglais").fill("Text");
  const sent = page.getByRole("region", { name: "2. Ce que le CRM envoie" });
  await sent.getByRole("button", { name: "Ajouter une information à envoyer" }).click();
  await sent.getByLabel("Nom attendu").fill("q");
  await expect(sent.getByLabel("Reçoit")).toHaveValue("0");

  // Only public sites are called, and in https. This CRM also calls this machine, for the tests.
  const address = sent.getByLabel("Adresse web");
  const attempt = page.getByRole("region", { name: "Essayer" });
  await attempt.getByLabel("Texte cherché").fill("12 quai");
  await address.fill("http://api.example.com/search");
  await attempt.getByRole("button", { name: "Appeler" }).click();
  await expect(sent.getByText(/^Cette adresse ne commence pas par « https:\/\/ »/)).toBeVisible();
  expect(site.state.calls).toEqual([]);

  // What it answers is then offered.
  await address.fill(`${site.state.url}/private`);
  await attempt.getByRole("button", { name: "Appeler" }).click();
  await expect(attempt.getByText(/^Le service refuse/)).toBeVisible();
  await gridOf(page).getByLabel("Clé d'accès demandée").selectOption("En-tête Authorization (Bearer)");
  await gridOf(page).getByLabel("Clé d'accès", { exact: true }).fill(site.state.key);
  await attempt.getByRole("button", { name: "Appeler" }).click();
  await expect(attempt.getByText("Réponse reçue : choisissez ce que vous en gardez.")).toBeVisible();
  const kept = page.getByRole("region", { name: "3. Ce qu'on garde de la réponse" });
  await expect(kept.getByLabel(/^Où est la liste des résultats/)).toHaveValue("features");
  for (const [path, name] of [["street", "Rue"], ["postcode", "Code postal"], ["city", "Ville"]] as const) {
    await kept.getByRole("button", { name: new RegExp(`^${path} `) }).click();
    await kept.getByLabel("Nom", { exact: true }).last().fill(name);
  }
  await expect(
    attempt.getByText("Réponse reçue : 12 quai des Belges, 13001, Marseille"),
  ).toBeVisible();
  await attempt.getByRole("button", { name: "Appeler" }).click();
  await expect(attempt.getByRole("listitem")).toHaveText(["12 quai du Port, 13002, Marseille"]);
  await button(page, "Créer le service").click();
  await expect(gridOf(page).getByText(/^Le service est créé/)).toBeVisible(SLOW);
  await expect(itsServices(page).getByRole("link", { name: "Trouver une adresse" })).toBeVisible();
  // The key is never shown again.
  await expect(gridOf(page).getByText("Enregistrée", { exact: true })).toBeVisible();
  expect(await page.content()).not.toContain(site.state.key);

  // Plugged into the addresses.
  await page.goto(`${recette}/objets/account/tables/accounts.addresses`);
  await gridOf(page).getByLabel("Service", { exact: true }).selectOption("Trouver une adresse", SLOW);
  await button(page, "Enregistrer le remplissage").click();
  await expect(gridOf(page).getByText("Choisissez au moins un champ à remplir.")).toBeVisible();
  await gridOf(page).getByLabel("Rue", { exact: true }).selectOption("← Rue");
  await gridOf(page).getByLabel("Code postal", { exact: true }).selectOption("← Code postal");
  await gridOf(page).getByLabel("Ville", { exact: true }).selectOption("← Ville");
  await button(page, "Enregistrer le remplissage").click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);

  // Changing it now tells where it is used, and it is not deleted.
  await page.goto(`${recette}/objets/nos-modules/postal`);
  await itsServices(page).getByRole("link", { name: "Trouver une adresse" }).click(SLOW);
  await kept.getByLabel("Nom", { exact: true }).last().fill("Commune", SLOW);
  await button(page, "Enregistrer").click();
  const dialog = page.getByRole("dialog");
  await expect(page.getByRole("dialog", { name: "Ce service est utilisé" })).toContainText("Adresse");
  await dialog.getByRole("button", { name: "Enregistrer quand même" }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible(SLOW);
  // Nor is what the addresses receive taken away.
  await kept.getByRole("button", { name: "Retirer « Commune »" }).click();
  await button(page, "Enregistrer").click();
  await expect(page.getByRole("dialog", { name: "Ce changement est impossible pour l'instant" })).toBeVisible();
  await dialog.getByRole("button", { name: "Fermer" }).last().click();
  await button(page, "Supprimer").click();
  await dialog.getByRole("button", { name: "Supprimer le service" }).click();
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
  const search = entry.getByRole("searchbox", { name: "Trouver une adresse" });
  const before = site.state.calls.length;
  await search.pressSequentially("12 quai", { delay: 40 });
  const proposals = entry.getByRole("list", { name: "Propositions" });
  await expect(proposals.getByRole("button")).toHaveText([
    "12 quai des Belges, 13001, Marseille",
    "12 quai du Port, 13002, Marseille",
  ]);
  expect(site.state.calls.slice(before)).toEqual(["GET /private?q=12+quai"]);
  await proposals.getByRole("button").last().click();
  await expect(entry.getByLabel("Ville")).toHaveValue("Marseille");
  await expect(entry.getByLabel("Code postal")).toHaveValue("13002");
  await expect(entry.getByText("Vous pouvez encore tout corriger.")).toBeVisible();
  await entry.getByLabel("Adresse", { exact: true }).fill("12 bis quai du Port");
  await entry.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(entry.getByText(refused)).toBeVisible();
  await entry.getByLabel("Quartier").fill("102");
  await entry.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(entry).toBeHidden(SLOW);
  await expect(seller.getByText("12 bis quai du Port").first()).toBeVisible();

  // Whatever the site does, they type by hand, and learn nothing of the reason.
  const down = "La recherche ne répond pas. Saisissez les informations à la main.";
  await seller.getByRole("button", { name: "Ajouter une adresse" }).click();
  for (const mood of ["large", "other", "slow"] as const) {
    site.state.mood = mood;
    await search.fill(`5 rue ${mood}`);
    await expect(entry.getByText(down)).toBeVisible(SLOW);
  }
  site.state.mood = "nothing";
  await search.fill("5 rue inconnue");
  await expect(entry.getByText("Aucun résultat. Précisez, ou saisissez à la main.")).toBeVisible();
  site.state.mood = "well";
  site.state.key = "another key";
  await search.fill("5 rue Neuve");
  await expect(entry.getByText(down)).toBeVisible();
  await entry.getByRole("button", { name: "Saisir à la main" }).click();
  await expect(search).toHaveCount(0);
  await entry.getByLabel("Adresse", { exact: true }).fill("5 rue Neuve");
  await entry.getByLabel("Ville").fill("Nantes");
  await entry.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(entry).toBeHidden(SLOW);
  await seller.close();

  // Whoever sets it sees the reason and since when, and gives the new key.
  await page.goto(`${recette}/objets/nos-modules/postal`);
  await itsServices(page).getByRole("link", { name: "Trouver une adresse" }).click(SLOW);
  await expect(page.getByText(/^Le service refuse la clé d'accès\. Première fois : /)).toBeVisible(SLOW);
  await button(page, "Changer").click();
  await gridOf(page).getByLabel("Clé d'accès", { exact: true }).fill(site.state.key);
  await button(page, "Enregistrer la clé").click();
  await expect(gridOf(page).getByText("Clé d'accès enregistrée.")).toBeVisible();
  await expect(page.getByText(/^Le service refuse la clé d'accès/)).toHaveCount(0);

  expect(failures).toEqual([]);
  await page.close();
});

test("what a service is given has a type and a norm, and each one says who proposes it", async ({
  browser,
}) => {
  test.slow();
  site.state.mood = "well";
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
  const its = itsServices(page).getByRole("listitem");
  await expect(its.first()).toHaveText("PrévenirProposé par le module « Adresses postales »");
  await expect(its.nth(1)).toHaveText("Créer une ficheProposé par le CRM");

  // Another module sees it once it says that it needs this one.
  const claims = `${recette}/objets/nos-modules/claims`;
  await page.goto(claims);
  await expect(its).toHaveCount(4, SLOW);
  await expect(itsServices(page).getByText("Prévenir")).toHaveCount(0);
  await claire(copy.id, "PUT", "/schemas/modules/claims", {
    labels: { fr: "Réclamations" },
    descriptions: {},
    needs: ["base", "postal"],
  });
  await page.goto(claims);
  await expect(its.first()).toHaveText("PrévenirProposé par le module « Adresses postales »", SLOW);
  expect(failures).toEqual([]);
  await page.close();
});
