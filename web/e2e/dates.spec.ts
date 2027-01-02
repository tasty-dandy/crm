import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3143";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("dates", ADDRESS, {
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

const grid = (page: Page, name: string) =>
  page.locator(".pg").filter({ has: page.getByRole("heading", { name, exact: true }) });
const labels = (fr: string, en = fr) => ({ fr, en });
/** So many days from now, as an input has it, then as it is shown. */
function day(days: number) {
  const date = new Date();
  date.setDate(date.getDate() + days);
  const typed = new Intl.DateTimeFormat("sv-SE").format(date);
  return { typed, shown: typed.split("-").toReversed().join("/") };
}

test("an event leaves at a date of the records", async ({ browser }) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const { claire, copy } = all;
  const on = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  await on("POST", "/environments/batch");
  const module = { key: "contracts", labels: labels("Contrats"), descriptions: {}, needs: ["base"] };
  await on("POST", "/schemas/modules", module);
  await on("POST", "/schemas/modules/contracts/objects", {
    key: "contract",
    labels: labels("Contrat", "Contract"),
    plurals: labels("Contrats", "Contracts"),
  });
  const schema = await on<{ id: string }>("PUT", "/schemas/tables/m_contracts.contract");
  for (const field of [
    { key: "ends_on", type: "date", labels: labels("Date de fin", "End date") },
    { key: "amount", type: "number", labels: labels("Montant", "Amount") },
    { key: "customer", type: "link", target: "accounts", labels: labels("Client", "Customer") },
  ]) {
    await on("POST", `/schemas/${schema.id}/fields`, field);
  }
  const event = await on<{ id: string; schema_id: string }>("POST", "/schemas/events", {
    module: "contracts",
    key: "to_renew",
    labels: labels("Contrat à renouveler", "Contract to renew"),
  });
  const amount = { key: "amount", type: "number", labels: labels("Montant", "Amount") };
  await on("POST", `/schemas/${event.schema_id}/fields`, amount);
  const definition = {
    matching: "all",
    conditions: [{ type: "field", field: "extended.amount", is: "above", value: 100 }],
  };
  await on("POST", "/guards", { labels: labels("Gros contrat"), object: "m_contracts:contract", definition });

  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(`${recette}/objets/evenements/tables/${event.id}`);
  const sent = page.getByRole("region", { name: "Ce qui le déclenche" });
  await expect(sent).toContainText("Pas encore utilisé", SLOW);
  await expect(page.getByRole("region", { name: "Ce qui l'écoute" })).toContainText("Personne");
  await sent.getByRole("link", { name: "Ajouter une date" }).click();

  const making = grid(page, "Nouvelle date");
  await expect(making.getByLabel("Objet", { exact: true })).toHaveValue("m_contracts:contract");
  await expect(making.getByLabel("Heure", { exact: true })).toHaveValue("08:00");
  const zone = making.getByLabel("Fuseau horaire", { exact: true });
  await expect(zone.getByRole("option")).toHaveText([
    "Celui de l'entreprise (Paris)",
    "Celui de : Compte (Client)",
  ]);
  await zone.selectOption("Celui de : Compte (Client)");
  await expect(making).toContainText("Trouvé grâce à son adresse principale.");
  await zone.selectOption("Celui de l'entreprise (Paris)");
  await making.getByLabel("Montant", { exact: true }).selectOption("Contrat › Montant");

  // What is refused is told where it is.
  await making.getByLabel("Délai").fill("4000");
  await making.getByRole("button", { name: "Ajouter une date" }).click();
  await expect(making.getByLabel("Délai")).toHaveAttribute("aria-invalid", "true");
  await making.getByLabel("Délai").fill("");
  await making.getByRole("button", { name: "Ajouter une date" }).click();
  await expect(making.getByLabel("Délai")).toHaveAttribute("aria-invalid", "true");
  await making.getByLabel("Délai").fill("30");

  // A guard looked at on the way does not lose what was typed.
  await making.getByLabel("Seulement si").selectOption("Gros contrat");
  await making.getByRole("button", { name: "Voir le guard" }).click();
  await expect(grid(page, "Gros contrat")).toBeVisible(SLOW);
  await page.goBack();
  await expect(making.getByLabel("Seulement si")).toHaveValue("gros_contrat", SLOW);
  await expect(making.getByLabel("Montant", { exact: true })).toHaveValue("record.extended.amount");
  await making.getByRole("button", { name: "Ajouter une date" }).click();
  const rule = grid(page, "30 jours avant Date de fin");
  await expect(rule).toContainText("La date est ajoutée.", SLOW);
  await expect(sent.getByRole("link", { name: "30 jours avant Date de fin" })).toHaveAttribute(
    "aria-current",
    "true",
  );
  const departures = page.getByRole("region", { name: "Prochains départs" });
  await expect(departures).toBeVisible();

  // The records, once the settings are closed.
  await on("POST", "/environments/batch/close", { name: "Contrats" });
  const contract = (name: string, days: number, amount = 1200) =>
    on<{ id: string }>("POST", "/records/contracts/contract", {
      name,
      assigned_user_id: null,
      extended: { ends_on: day(days).typed, amount },
    });
  await page.reload();
  await expect(departures).toContainText("Aucun départ prévu.", SLOW);
  const moved = await contract("Contrat Brasserie du Port", 60);
  await contract("Contrat Hôtel des Halles", 10);
  const table = departures.getByRole("table");
  await expect(async () => {
    await page.reload();
    await expect(table.getByRole("row")).toHaveCount(3, { timeout: 3_000 });
  }).toPass(SLOW);
  await on("PUT", `/records/contracts/contract/${moved.id}`, {
    version: 1,
    record: {
      name: "Contrat Brasserie du Port",
      assigned_user_id: null,
      extended: { ends_on: day(90).typed, amount: 1200 },
    },
  });
  const planned = table.getByRole("row", { name: /^Contrat Brasserie du Port/ });
  await expect(async () => {
    await page.reload();
    await expect(planned).toContainText("date modifiée aujourd'hui", { timeout: 3_000 });
  }).toPass(SLOW);
  await expect(planned).toContainText(day(90).shown);
  await expect(planned).toContainText(`${day(60).shown} à 08:00`);
  const late = table.getByRole("row", { name: /^Contrat Hôtel des Halles/ });
  await expect(late).toContainText("Ne partira pas");
  await expect(late).toContainText(`Le ${day(-20).shown} à 08:00 était déjà passé à la saisie`);
  await expect(planned.getByRole("link")).toHaveAttribute("href", new RegExp(`${moved.id}$`));

  // A version was just made: it can be changed again at once.
  await expect(rule.getByRole("button", { name: "Supprimer" })).toBeVisible();
  await expect(sent.getByRole("link", { name: "Ajouter une date" })).toBeVisible();

  // Whoever does not see these records does not learn their names.
  await on("POST", "/environments/batch");
  const hugo = await pageOf(browser, await member(all, "Hugo", ["accounts.read"]));
  await on("POST", "/environments/batch/close", { name: "Hugo" });
  await hugo.goto(page.url());
  const hidden = hugo.getByRole("region", { name: "Prochains départs" });
  await expect(hidden).toContainText("Vous n'avez pas le droit de voir ces fiches.", SLOW);
  await expect(hugo.getByText("Brasserie du Port")).toHaveCount(0);
  // It is read, not changed.
  const read = grid(hugo, "30 jours avant Date de fin");
  await expect(read).toContainText("Lecture seule");
  await expect(read).toContainText("30 jours avant");
  await expect(read.locator("input, select")).toHaveCount(0);
  await expect(read.getByRole("button", { name: "Supprimer" })).toHaveCount(0);
  await expect(hugo.getByRole("link", { name: "Ajouter une date" })).toHaveCount(0);
  await hugo.context().close();

  // The company is elsewhere: the time stays, the moment does not.
  await on("POST", "/environments/batch");
  await page.goto(`${recette}/reglages`);
  const place = page.getByRole("form", { name: "Fuseau horaire" });
  const chosen = place.getByLabel("Fuseau horaire", { exact: true });
  await expect(chosen).toHaveValue("Europe/Paris", SLOW);
  await expect(place).toContainText("Sert partout où rien d'autre n'est choisi.");
  await chosen.selectOption("Indian/Reunion");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(place).toContainText("Réglages enregistrés.");
  await page.goto(`${recette}/objets/evenements/tables/${event.id}`);
  await sent.getByRole("link", { name: "30 jours avant Date de fin" }).click();
  await expect(rule.getByLabel("Fuseau horaire")).toContainText("Celui de l'entreprise (Reunion)");
  await rule.getByLabel("Délai").fill("7");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid(page, "7 jours avant Date de fin")).toContainText("Modifications enregistrées.");

  // What uses the field leads here.
  await grid(page, "7 jours avant Date de fin").getByRole("button", { name: "Supprimer" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer cette date" }).click();
  await expect(sent).toContainText("Pas encore utilisé");
  expect(failures).toEqual([]);
});
