import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3142";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_texts", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });

const gridOf = (page: Page) => page.locator(".pg");
const save = (page: Page) =>
  page.getByRole("button", { name: "Enregistrer", exact: true }).click();
const saved = (page: Page) => gridOf(page).getByText("Modifications enregistrées.");
const nameOf = (page: Page) =>
  page
    .getByRole("region", { name: "Ce que l'action remplit" })
    .getByRole("group", { name: "Nom", exact: true });

test("a text is composed, tried on a record, then chosen by a guard", async ({ browser }) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  const ticket = { key: "ticket", labels: labels("Ticket"), plurals: labels("Tickets") };
  await claire(copy.id, "POST", "/schemas/modules/support/objects", ticket);
  const schema = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/accounts");
  const fields = `/schemas/${schema.id}/fields`;
  const city = { key: "city", type: "text", labels: labels("Ville") };
  const { id: cityId } = await claire<{ id: string }>(copy.id, "POST", fields, city);
  const action = {
    key: "action_1",
    service: "crm:create_record",
    context: { object: "m_support:ticket" },
    values: { name: { mode: "constant", value: "Livrer" } },
  };
  const { id: workflow } = await claire<{ id: string }>(copy.id, "POST", "/workflows/support", {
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
        { key: "running", labels: labels("En cours"), actions: [action], transitions: [] },
      ],
    },
  });
  // Records only change without a batch, and settings with one.
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Workflow" });
  const account = async (name: string, status: string) =>
    (await claire<{ id: string }>(copy.id, "POST", "/accounts", { name, status, extended: {} })).id;
  await account("Brasserie du Quai", "customer");
  // What looks like a hole there is only a name.
  const odd = "Chez {record.fields.name}";
  await account(odd, "prospect");
  await account("é".repeat(250), "customer");
  await claire(copy.id, "POST", "/environments/batch");

  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;
  const open = async () => {
    await page.goto(`${recette}/objets/workflows/${workflow}`);
    await listed(page);
    const steps = page.getByRole("list", { name: "Étapes" });
    await steps.getByRole("button", { name: /^En cours/ }).click(SLOW);
    await gridOf(page).getByRole("button", { name: /Créer une fiche : Ticket/ }).click();
  };
  await open();
  const name = nameOf(page);

  // Words, then what the record says.
  await name.getByLabel("D'où vient sa valeur").selectOption("Texte à composer");
  await expect(name.getByText("À remplir.")).toBeVisible();
  await name.getByRole("textbox", { name: "Texte", exact: true }).fill("Livrer la tireuse chez ");
  const insert = async (what: string) => {
    await name.getByRole("button", { name: "Insérer une information" }).click();
    await name.getByLabel("Information", { exact: true }).selectOption(what);
    await name.getByRole("button", { name: "Insérer", exact: true }).click();
  };
  await insert("record.fields.name");
  // The cursor is just after it.
  await page.keyboard.type(" à ");
  await insert("record.extended.city");
  await page.keyboard.type(" demain");

  // The result is there at once, and follows what is typed.
  await name.getByRole("button", { name: "Essayer avec une fiche d'exemple" }).click();
  const example = name.getByRole("group", { name: "Fiche d'exemple" });
  const choose = async (record: string) => {
    await example.getByRole("searchbox").fill(record.slice(0, 20));
    await example.getByRole("button", { name: record }).click();
  };
  await choose("Brasserie du Quai");
  const result = name.getByRole("status");
  await expect(result).toHaveText("Livrer la tireuse chez Brasserie du Quai à demain");
  const settings = name.getByRole("group", { name: "Le trou « Compte · Ville »" });
  await settings.getByLabel("Si c'est vide").fill("une adresse à préciser");
  await expect(result).toHaveText(
    "Livrer la tireuse chez Brasserie du Quai à une adresse à préciser demain",
  );
  await name.getByRole("button", { name: "Compte · Nom", exact: true }).click();
  await name.getByLabel("Présentation").selectOption("En majuscules");
  await expect(result).toContainText("chez BRASSERIE DU QUAI à");
  await example.getByRole("button", { name: "Changer" }).click();
  await choose(odd);
  await expect(result).toContainText("chez CHEZ {RECORD.FIELDS.NAME} à");

  // Too long: told now, and never cut.
  await example.getByRole("button", { name: "Changer" }).click();
  await choose("é".repeat(250));
  await expect(result).toContainText("Ce texte serait refusé. 255 caractères au maximum.");
  await example.getByRole("button", { name: "Changer" }).click();
  await choose("Brasserie du Quai");

  // By the keyboard: the first press chooses the hole, the second one takes it away.
  const last = name.getByRole("textbox", { name: "Texte, partie 3" });
  await last.press("Home");
  await last.press("Backspace");
  const hole = name.getByRole("button", { name: "Compte · Ville", exact: true });
  await expect(hole).toBeFocused();
  await expect(hole).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("ArrowRight");
  await expect(last).toBeFocused();
  await last.fill("");
  await save(page);
  await expect(saved(page)).toBeVisible();

  // Another name for the field: the text follows. It cannot go away.
  const renamed = { labels: labels("Commune"), multiple: false, required: false, position: 0 };
  await claire(copy.id, "PUT", `${fields}/${cityId}`, renamed);
  const deleted = await fetch(`${HOME}/api${fields}/${cityId}`, {
    method: "DELETE",
    headers: { authorization: `Bearer ${all.token}`, "x-tenant": copy.id },
  });
  expect(deleted.status).toBe(409);
  await open();
  await expect(name.getByRole("button", { name: "Compte · Commune", exact: true })).toBeVisible();

  // A text for each case. The guard is made on the way.
  await name.getByLabel("D'où vient sa valeur").selectOption("Texte selon le cas");
  const first = name.getByRole("group", { name: "Cas 1", exact: true });
  await first.getByRole("textbox", { name: "Alors" }).fill("Livraison habituelle");
  await name.getByRole("textbox", { name: "Sinon" }).fill("Première livraison, prévoir la visite");
  await save(page);
  await expect(first.getByText("À remplir.")).toBeVisible();
  await first.getByRole("button", { name: "Nouveau guard" }).click();
  await page.getByRole("textbox", { name: "Nom", exact: true }).fill("Est client", SLOW);
  await page.getByRole("textbox", { name: "Nom en anglais" }).fill("Is customer");
  await page.getByRole("button", { name: "Condition sur : compte" }).click();
  await page.getByLabel("Information", { exact: true }).selectOption("Statut");
  await page.getByLabel("Valeur", { exact: true }).selectOption("Client");
  await page.getByRole("button", { name: "Créer et revenir" }).click();
  await expect(first.getByLabel("Si", { exact: true })).toHaveValue(/.+/, SLOW);
  await expect(first.getByRole("textbox", { name: "Alors" })).toHaveValue("Livraison habituelle");
  await name.getByRole("button", { name: "Essayer avec une fiche d'exemple" }).click();
  await choose("Brasserie du Quai");
  await expect(result).toHaveText("Cas 1Livraison habituelle");
  await example.getByRole("button", { name: "Changer" }).click();
  await choose(odd);
  await expect(result).toHaveText("SinonPremière livraison, prévoir la visite");
  await save(page);
  await expect(saved(page)).toBeVisible();
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Textes" });

  // On a record that starts now, the ticket has this name.
  const port = await account("Brasserie du Port", "customer");
  await page.goto(`${recette}/comptes/${port}`);
  const card = page.getByRole("region", { name: "Installation", exact: true });
  await card.getByRole("button", { name: "Lancer", exact: true }).click(SLOW);
  await expect(card.locator("[aria-current=step]")).toHaveText("En cours");
  await expect(page.getByRole("link", { name: "Ticket, fiche créée : Livraison habituelle" })).toBeVisible(SLOW);
  expect(failures).toEqual([]);
});
