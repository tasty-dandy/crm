import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3150";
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
  stop = await startEmpty("workflow_origins", ADDRESS, {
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
const shot = async (page: Page, name: string) => {
  if (!process.env["SHOTS"]) return;
  await page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true });
};

test("a start chooses the record to follow, and the click stays known", async ({ browser }) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await inCopy("POST", "/schemas/modules", module);
  const ticket = { key: "ticket", labels: labels("Ticket"), plurals: labels("Tickets") };
  await inCopy("POST", "/schemas/modules/support/objects", ticket);
  const event = await inCopy<{ schema_id: string }>("POST", "/schemas/events", {
    module: "support",
    key: "installation_requested",
    labels: labels("Installation demandée"),
  });
  const wished = { key: "wished_date", type: "date", labels: labels("Date souhaitée") };
  await inCopy("POST", `/schemas/${event.schema_id}/fields`, wished);
  const contacts = await inCopy<{ id: string }>("PUT", "/schemas/tables/contacts");
  await inCopy("POST", `/schemas/${contacts.id}/fields`, {
    key: "main_account",
    type: "link",
    target: "accounts",
    labels: labels("Compte principal"),
  });
  const action = {
    key: "action_1",
    service: "crm:create_record",
    context: { object: "m_support:ticket" },
    values: { name: { mode: "constant", value: "Rappeler" } },
  };
  const { id } = await inCopy<{ id: string }>("POST", "/workflows/support", {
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
          actions: [action],
          transitions: [{ button: { labels: labels("Lancer") }, to: "running" }],
        },
        { key: "running", labels: labels("En cours"), transitions: [] },
      ],
    },
  });

  const button = {
    event: "m_support.event:support.installation_requested",
    values: { wished_date: { mode: "constant", value: "2027-03-01" } },
  };
  const widget = await inCopy<{ key: string }>("POST", "/widgets", {
    key: "request",
    labels: labels("Demander une installation"),
    component: "button",
    object: "contact",
    definition: { button },
  });
  const layout = "/widgets/screens/contact/layout";
  const { version } = await inCopy<{ version: string | null }>("GET", layout);
  const content = [{ type: "widget", key: "ask", widget: widget.key, path: [] }];
  await inCopy("PUT", layout, {
    version,
    sections: [{ key: "top", width: "full", arrangement: "top", content }],
  });

  const recette = `${HOME}/${all.copy.slug}`;
  const page = await pageOf(browser, all.token);
  page.setDefaultTimeout(30_000);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(`${recette}/objets/workflows/${id}`);
  await listed(page);

  // An event of the company: its own type of record needs nothing.
  const steps = page.getByRole("list", { name: "Étapes" });
  const start = steps.getByRole("button", { name: /^Départ/ });
  await start.click(SLOW);
  const starts = page.getByRole("region", { name: "Démarre quand" });
  await starts.getByLabel("Évènement", { exact: true }).selectOption("event.support.installation_requested");
  const followed = starts.getByRole("group", { name: "La fiche suivie" });
  await expect(followed.getByText(/Envoyé depuis\s: compte/i)).toBeVisible();

  // From a contact, it is the account of a link.
  await followed.getByRole("button", { name: /Envoyé depuis\s: contact/i }).click();
  const link = followed.getByRole("combobox", { name: /Envoyé depuis\s: contact/i });
  await expect(link).toHaveValue("record.extended.main_account");
  await shot(page, "1-reglage-du-depart");

  // One that may lead to several is refused at once, and by the server.
  const several = (await link.locator("option").allTextContents()).find((one) =>
    one.includes("(plusieurs fiches)"),
  );
  await link.selectOption({ label: several! });
  await expect(link).toHaveAttribute("aria-invalid", "true");
  await expect(followed).toContainText("Choisissez plutôt « Compte principal »");
  await shot(page, "2-lien-vers-plusieurs-refuse");
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  const ready = steps.getByRole("button", { name: /^À préparer/ });

  // Refused late, once it is put right: whoever goes on stays where they are.
  const sending = "**/api/workflows/support/installation";
  let answer = () => {};
  const held = new Promise<void>((resolve) => (answer = resolve));
  await page.route(sending, async (route) => {
    await held;
    await route.continue();
  });
  const refused = page.waitForResponse(sending);
  await save.click();
  await expect(save).toHaveAttribute("aria-busy", "true");
  await link.selectOption("record.extended.main_account");
  await ready.click();
  answer();
  expect((await refused).status()).toBe(422);
  await expect(save).not.toHaveAttribute("aria-busy", "true");
  await expect(ready).toHaveAttribute("aria-pressed", "true");
  await expect(link).toHaveCount(0);
  await page.unroute(sending);

  // Nothing was changed meanwhile: it shows where it is.
  await start.click();
  await link.selectOption({ label: several! });
  await ready.click();
  await save.click();
  await expect(link).toHaveAttribute("aria-invalid", "true");
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toHaveCount(0);
  await link.selectOption("record.extended.main_account");

  // The action writes who sent it and what it said.
  await ready.click();
  await gridOf(page).getByRole("button", { name: /Créer une fiche : Ticket/ }).click();
  const name = page
    .getByRole("region", { name: "Ce que l'action remplit" })
    .getByRole("group", { name: "Nom", exact: true });
  await name.getByLabel("D'où vient sa valeur").selectOption("Texte à composer");
  await name.getByRole("textbox", { name: "Texte", exact: true }).fill("Rappeler ");
  const insert = async (what: string) => {
    await name.getByRole("button", { name: "Insérer une information" }).click();
    await name.getByLabel("Information", { exact: true }).selectOption(what);
    await name.getByRole("button", { name: "Insérer", exact: true }).click();
  };
  await insert("origin.contact.fields.first_name");
  await page.keyboard.type(" ");
  await insert("origin.contact.fields.last_name");
  await page.keyboard.type(" pour le ");
  await insert("started.support.installation_requested.extended.wished_date");
  await save.click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await page.reload();
  await listed(page);
  await start.click(SLOW);
  await expect(link).toHaveValue("record.extended.main_account", SLOW);

  // A guard made on the way can be about what the event says.
  await starts.getByRole("button", { name: "Nouveau guard" }).click();
  await expect(page.getByRole("heading", { name: "Nouveau guard" }).first()).toBeVisible();
  await page.getByRole("textbox", { name: "Nom", exact: true }).fill("Date connue");
  await page.getByRole("textbox", { name: "Nom en anglais" }).fill("Known date");
  await gridOf(page).getByLabel("Porte sur", { exact: true }).selectOption("Installation demandée");
  await expect(gridOf(page)).toContainText("Un évènement ne s'essaie pas ici");
  await page.getByRole("button", { name: "Condition sur : installation demandée" }).click();
  await page.getByLabel("Information", { exact: true }).selectOption("Date souhaitée");
  await page.getByLabel("Comparaison").selectOption("est rempli");
  await page.getByRole("button", { name: "Créer et revenir" }).click();
  const condition = starts.getByLabel("Si (facultatif)");
  await expect(condition).toHaveValue(/.+/);
  await expect(condition.locator("optgroup")).toHaveAttribute(
    "label",
    /^Évènement de départ «\sInstallation demandée\s»$/,
  );
  await save.click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();

  await inCopy("POST", "/environments/batch/close", { name: "Installation" });
  const quai = await inCopy<{ id: string }>("POST", "/accounts", {
    name: "Brasserie du Quai",
    status: "customer",
    extended: {},
  });
  const contact = (first_name: string, last_name: string, main_account: string | null) =>
    inCopy<{ id: string }>("POST", "/contacts", {
      contact: { first_name, last_name, extended: { main_account } },
    });
  const claire = await contact("Claire", "Morvan", quai.id);
  const paul = await contact("Paul", "Riou", null);
  for (const record of [claire.id, paul.id]) {
    await page.goto(`${recette}/contacts/${record}`);
    await page
      .getByRole("button", { name: "Demander une installation", exact: true })
      .click(SLOW);
    await expect(page.locator(".widget-button")).toContainText("C'est fait.");
  }

  await expect
    .poll(async () => JSON.stringify(await inCopy("GET", `/accounts/${quai.id}/history`)), SLOW)
    .toContain("workflow_instance");
  await page.goto(`${recette}/comptes/${quai.id}`);
  const installation = page.getByRole("region", { name: "Installation", exact: true }).first();
  await expect(installation).toContainText("À préparer", SLOW);
  await expect(page.getByText(/Rappeler Claire Morvan pour le 01\/03\/2027/).first()).toBeVisible();
  await shot(page, "3-fiche-suivie");

  // Without any account, the history says why nothing started.
  await expect
    .poll(async () => JSON.stringify(await inCopy("GET", `/contacts/${paul.id}/history`)), SLOW)
    .toContain("workflow_refusal");
  await page.goto(`${recette}/contacts/${paul.id}`);
  await expect(
    page.getByText("« Compte principal » est vide sur cette fiche : il n'y a aucune fiche à suivre."),
  ).toBeVisible(SLOW);
  await shot(page, "4-rien-ne-demarre");
  expect(failures).toEqual([]);
});
