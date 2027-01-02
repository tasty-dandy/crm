import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3151";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

if (process.env["SHOTS"]) {
  test.use({ viewport: { width: 1440, height: 1500 }, deviceScaleFactor: 2 });
}

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_events", ADDRESS, {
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
const labels = (fr: string) => ({ fr });

const gridOf = (page: Page) => page.locator(".pg");
const button = (page: Page, name: string) =>
  gridOf(page).getByRole("button", { name, exact: true });
const region = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const shot = async (page: Page, name: string) => {
  if (!process.env["SHOTS"]) return;
  await page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true });
};

const UNHEARD = "Rien n'écoute cet évènement pour le moment.";

/** A workflow with a single step, that sends this event on entering it. */
const answering = (key: string, name: string, starts: string[], sends: string) => ({
  key,
  labels: labels(name),
  object: "contact",
  definition: {
    multiple: true,
    starts: starts.map((event) => ({ event })),
    steps: [
      {
        key: "only",
        labels: labels("À traiter"),
        actions: [
          {
            key: "action_1",
            service: "crm:send_event",
            context: { object: "contact", event: `m_support.event:support.${sends}` },
            values: { record: { mode: "link", source: "record" } },
          },
        ],
        transitions: [],
      },
    ],
  },
});

test("the end of a workflow starts another one, and a loop stops", async ({ browser }) => {
  test.setTimeout(240_000);
  const all = await norelia();
  const { claire, copy } = all;
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    claire<T>(copy.id, method, path, body);
  const modules = "/schemas/modules";
  const module = (key: string, name: string, needs: string[]) =>
    inCopy("POST", modules, { key, labels: labels(name), descriptions: {}, needs });
  await inCopy("POST", "/environments/batch");
  await module("follow_up", "Suivi", ["base"]);
  await module("support", "Support", ["base", "follow_up"]);
  const event = (module: string, key: string, name: string) =>
    inCopy<{ schema_id: string }>("POST", "/schemas/events", { module, key, labels: labels(name) });
  const done = await event("follow_up", "installation_done", "Installation terminée");
  for (const field of [
    { key: "client", type: "text", labels: labels("Client"), required: true },
    { key: "day", type: "date", labels: labels("Date de fin") },
    { key: "note", type: "text", labels: labels("Remarque") },
  ]) {
    await inCopy("POST", `/schemas/${done.schema_id}/fields`, field);
  }
  await inCopy("POST", "/workflows/support", {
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
          transitions: [{ button: { labels: labels("Terminer") }, to: "closed" }],
        },
        { key: "closed", labels: labels("Terminée"), transitions: [] },
      ],
    },
  });
  await event("support", "ping", "À relancer");
  await event("support", "pong", "Relance faite");
  const first = answering("reminder", "Relance", ["contact.created", "event.support.ping"], "pong");
  await inCopy("POST", "/workflows/support", first);
  await inCopy("POST", "/workflows/support", answering("check", "Contrôle", ["event.support.pong"], "ping"));
  const seller = await member(all, "Hugo", ["accounts.write", "contacts.write"]);

  // The service is with the others of the CRM. Its event gives the fields.
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/nos-modules/support`);
  const its = await opened(page, "Workflows");
  await its.getByRole("link", { name: "Installation", exact: true }).click(SLOW);
  await listed(page);
  const closed = page
    .getByRole("list", { name: "Étapes" })
    .getByRole("button", { name: /^Terminée/ });
  await closed.click(SLOW);
  await button(page, "+ Ajouter une action").click();
  await gridOf(page).getByRole("button", { name: /^Déclencher un évènement/ }).click(SLOW);
  await gridOf(page).getByLabel("Évènement", { exact: true }).selectOption("Installation terminée");
  const filled = region(page, "Ce que l'évènement transmet");
  await expect(filled).toContainText("À régler avant d'enregistrer : Client.");
  // The record that it leaves from is not a choice.
  await expect(filled.getByRole("group", { name: "Compte", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  const client = filled.getByRole("group", { name: "Client", exact: true });
  await expect(client).toContainText("À remplir.");
  await client.getByLabel("D'où vient sa valeur").selectOption("Copiée d'une fiche");
  await client.getByLabel("Champ à copier").selectOption("Nom");
  const day = filled.getByRole("group", { name: "Date de fin", exact: true });
  await day.getByLabel("D'où vient sa valeur").selectOption("Date calculée");
  await expect(filled.getByRole("group", { name: "Remarque", exact: true })).toContainText(
    "L'évènement partira sans ce champ.",
  );

  // Nobody hears it: this is said, and refuses nothing.
  const effect = region(page, "Ce que l'action déclenche");
  await expect(effect).toContainText(UNHEARD);
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(gridOf(page).getByText("Modifications enregistrées.")).toBeVisible();
  await shot(page, "1-nobody-hears");

  await inCopy("POST", "/workflows/follow_up", {
    key: "customer",
    labels: labels("Suivi client"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "event.follow_up.installation_done" }],
      steps: [{ key: "call", labels: labels("À appeler"), transitions: [] }],
    },
  });
  // A text there depends on what the event says.
  const known = { type: "field", field: "extended.client", is: "is", value: "ACME" };
  await inCopy("POST", "/guards", {
    labels: labels("Client ACME"),
    object: "m_follow_up.event:follow_up.installation_done",
    definition: { matching: "all", conditions: [known] },
  });
  await page.reload();
  await listed(page);
  await expect(closed).toContainText("1. Déclencher « Installation terminée »", SLOW);
  await closed.click();
  await gridOf(page).getByRole("button", { name: /Déclencher « Installation terminée »/ }).click();
  await expect(effect).toContainText("Workflow « Suivi client » : démarrage", SLOW);
  await expect(effect).not.toContainText(UNHEARD);
  await expect(filled).toBeVisible();
  await shot(page, "2-settings");
  await inCopy("POST", "/environments/batch/close", { name: "Installation" });

  // The end of the first one starts the other one on the same record.
  const account = { name: "ACME", status: "customer" };
  const { id } = await inCopy<{ id: string }>("POST", "/accounts", account);
  const hugo = await pageOf(browser, seller);
  hugo.on("pageerror", (error) => failures.push(error.message));
  await hugo.goto(`${recette}/comptes/${id}`);
  await region(hugo, "Installation").getByRole("button", { name: "Terminer", exact: true }).click(SLOW);
  const next = region(hugo, "Suivi client");
  await expect(next).toContainText("À appeler", SLOW);
  const history = hugo.locator(".timeline");
  await expect(history).toContainText(
    "Déclenché par le workflow « Installation », à l'étape « Terminée »",
    SLOW,
  );
  await expect(history).toContainText("A déclenché « Installation terminée »");
  await shot(hugo, "3-history");

  // Two workflows that answer each other are stopped, and the record says which ones.
  const contact = { contact: { first_name: "Inès", last_name: "Roy" } };
  const ines = await inCopy<{ id: string }>("POST", "/contacts", contact);
  await hugo.goto(`${recette}/contacts/${ines.id}`);
  const stopped = region(hugo, "« Relance » n'a pas pu démarrer");
  await expect(stopped).toContainText(
    "Ce workflow et « Contrôle » se relancent entre eux sans fin : il est arrêté avant de revenir à l'étape « À traiter ».",
    SLOW,
  );
  await shot(hugo, "4-loop");

  // A record chosen as an example says nothing of the event: the trial tells it.
  await inCopy("POST", "/environments/batch");
  await inCopy("POST", "/workflows/follow_up", {
    key: "thanks",
    labels: labels("Remerciement"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "event.follow_up.installation_done" }],
      steps: [
        {
          key: "thanked",
          labels: labels("À remercier"),
          transitions: [],
          actions: [
            {
              key: "contact",
              service: "crm:create_record",
              context: { object: "contact" },
              values: {
                last_name: {
                  mode: "cases",
                  cases: [{ guard: "client_acme", text: [{ text: "Service ACME" }] }],
                  otherwise: [{ text: "Service client" }],
                },
              },
            },
          ],
        },
      ],
    },
  });
  await page.goto(`${recette}/objets/nos-modules/follow_up`);
  await (await opened(page, "Workflows"))
    .getByRole("link", { name: "Remerciement", exact: true })
    .click(SLOW);
  await listed(page);
  await page
    .getByRole("list", { name: "Étapes" })
    .getByRole("button", { name: /^À remercier/ })
    .click(SLOW);
  await gridOf(page).getByRole("button", { name: /Créer une fiche.*Contact/ }).click();
  const name = page.getByRole("group", { name: "Nom", exact: true });
  await name.getByRole("button", { name: "Essayer avec une fiche d'exemple" }).click();
  const example = name.getByRole("group", { name: "Fiche d'exemple" });
  await example.getByRole("searchbox").fill("ACME");
  await example.getByRole("button", { name: "ACME" }).click();
  const result = name.getByRole("status");
  await expect(result).toContainText("Le cas 1 ne peut pas être essayé ici");
  await expect(result).toContainText("Service client");
  await shot(page, "5-trial");
  expect(failures).toEqual([]);
});
