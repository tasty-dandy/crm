import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3149";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

if (process.env["SHOTS"]) {
  test.use({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 2 });
}

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let all: Awaited<ReturnType<typeof norelia>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_rescue", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
  all = await norelia();
});

test.afterAll(() => {
  stop();
  git.stop();
});

const { norelia, member, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });
const TICKET = "m_support:ticket";
const TICKETS = "/records/support/ticket";

// Pictures of the screens, for people to look at.
const shot = async (page: Page, name: string) => {
  if (process.env["SHOTS"]) {
    await page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png` });
  }
};

test("a record that is stuck is forced, or goes to the new version", async ({ browser }) => {
  test.setTimeout(300_000);
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  const object = { key: "ticket", labels: labels("Ticket"), plurals: labels("Tickets") };
  await claire(copy.id, "POST", "/schemas/modules/support/objects", object);
  const table = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/m_support.ticket");
  const closed = { key: "closed", type: "boolean", labels: labels("Clôturé") };
  await claire(copy.id, "POST", `/schemas/${table.id}/fields`, closed);
  const accounts = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/accounts");
  const folder = { key: "folder", type: "text", labels: labels("Numéro de dossier") };
  await claire(copy.id, "POST", `/schemas/${accounts.id}/fields`, folder);
  const is = { type: "field", field: "extended.closed", is: "is", value: true };
  await claire(copy.id, "POST", "/guards", {
    key: "closed",
    labels: labels("Est clôturé"),
    object: TICKET,
    definition: { matching: "all", conditions: [is] },
  });
  const action = (name: string, rank: number) => ({
    key: `action_${rank + 1}`,
    service: "crm:create_record",
    context: { object: TICKET },
    values: { name: { mode: "constant", value: name } },
  });
  const close = {
    button: { labels: labels("Clôturer") },
    records: { object: TICKET, count: { guard: "closed", quantity: "all" } },
    otherwise: labels("Il reste un ticket à clôturer."),
  };
  const running = {
    key: "running",
    labels: labels("En cours"),
    actions: ["Livrer la tireuse", "Former l'équipe"].map(action),
  };
  const ready = {
    key: "ready",
    labels: labels("À préparer"),
    fields: ["extended.folder"],
    transitions: [{ button: { labels: labels("Lancer") }, to: "running" }],
  };
  const done = { key: "done", labels: labels("Clôturé"), transitions: [] };
  const definition = (steps: object[]) => ({
    multiple: false,
    starts: [{ event: "account.created" }],
    steps,
  });
  await claire(copy.id, "POST", "/workflows/support", {
    key: "installation",
    labels: labels("Installation"),
    object: "account",
    definition: definition([ready, { ...running, transitions: [{ ...close, to: "done" }] }, done]),
  });
  const helper = await member(all, "Hugo", ["accounts.write", "workflows.force"]);
  const seller = await member(all, "Lea", ["accounts.write"]);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Installation" });

  const made: string[] = [];
  for (const name of ["Café des Arts", "Brasserie du Quai"]) {
    const account = { name, status: "customer", extended: { folder: "D-7" } };
    made.push((await claire<{ id: string }>(copy.id, "POST", "/accounts", account)).id);
  }
  const recette = `${HOME}/${copy.slug}`;
  const failures: string[] = [];
  const opening = async (token: string, id: string) => {
    const page = await pageOf(browser, token);
    page.on("pageerror", (error) => failures.push(error.message));
    await page.goto(`${recette}/comptes/${id}`);
    const card = page.getByRole("region", { name: "Installation", exact: true });
    return { page, card, at: card.locator("[aria-current=step]") };
  };

  // Hugo has the right to force. The keyboard is enough.
  const hugo = await opening(helper, made[0]!);
  await hugo.card.getByRole("button", { name: "Lancer", exact: true }).click(SLOW);
  await expect(hugo.at).toHaveText("En cours", SLOW);
  // The sentence comes with the click, not before.
  await expect(hugo.card.getByText("Il reste un ticket à clôturer.")).toHaveCount(0);
  await hugo.card.getByRole("button", { name: "Clôturer", exact: true }).click();
  await expect(hugo.card.getByRole("alert")).toHaveText("Il reste un ticket à clôturer.", SLOW);
  await expect(hugo.at).toHaveText("En cours");
  const force = hugo.card.getByRole("button", { name: "Forcer « Clôturer »" });
  await force.press("Enter");
  const forcing = hugo.page.getByRole("dialog", { name: "Forcer « Clôturer » ?" });
  await expect(forcing).toContainText("Condition non remplie : Il reste un ticket à clôturer.");
  const reason = forcing.getByLabel("Raison", { exact: true });
  await expect(reason).toBeFocused();
  await reason.fill("   ");
  await reason.press("Enter");
  await expect(reason).toHaveAttribute("aria-invalid", "true");
  await expect(reason).toBeFocused();
  await reason.fill("Le client a annulé la formation");
  await expect(reason).not.toHaveAttribute("aria-invalid");
  await shot(hugo.page, "forcer-fenetre");
  await reason.press("Enter");
  await expect(hugo.at).toHaveText("Clôturé", SLOW);
  const told = hugo.page.getByText("a forcé « Installation » : En cours → Clôturé");
  await expect(told).toBeVisible(SLOW);
  await expect(hugo.page.getByText("Raison : Le client a annulé la formation")).toBeVisible();
  await expect(hugo.page.getByText("0 sur 2")).toBeVisible();
  await told.scrollIntoViewIfNeeded();
  await shot(hugo.page, "forcer-historique");

  // Lea does not have it, and only an administrator changes the version.
  const lea = await opening(seller, made[1]!);
  await lea.card.getByRole("button", { name: "Lancer", exact: true }).click(SLOW);
  await expect(lea.at).toHaveText("En cours", SLOW);
  await expect(lea.card.getByRole("button", { name: /^Forcer/ })).toHaveCount(0);

  // The next version has no « À préparer », and one step more.
  await claire(copy.id, "POST", "/environments/batch");
  const check = {
    key: "check",
    labels: labels("Contrôle"),
    transitions: [{ button: { labels: labels("Terminer") }, to: "done" }],
  };
  await claire(copy.id, "PUT", "/workflows/support/installation", {
    version: 1,
    labels: labels("Installation"),
    definition: definition([
      { ...running, transitions: [{ button: { labels: labels("Contrôler") }, to: "check" }] },
      check,
      done,
    ]),
  });
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Contrôle" });

  // From the versions of the workflow to the record.
  const page = await pageOf(browser, all.token);
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(`${recette}/objets/nos-modules/support`);
  const its = await opened(page, "Workflows");
  await its.getByRole("link", { name: "Installation", exact: true }).click(SLOW);
  const versions = page.getByRole("table", { name: "Versions" });
  const second = versions.getByRole("row", { name: /^Version 2/ });
  await expect(second).toContainText("En cours, Contrôle, Clôturé", SLOW);
  await expect(second).toContainText("Pour les nouvelles fiches");
  const first = versions.getByRole("row", { name: /^Version 1/ });
  await expect(first).toContainText("Se termine");
  await versions.scrollIntoViewIfNeeded();
  await shot(page, "versions-tableau");
  await first.getByRole("button", { name: "1 compte sur la version 1" }).click();
  const followers = page.getByRole("dialog", { name: "1 compte sur la version 1" });
  await expect(followers).toContainText("En cours", SLOW);
  await shot(page, "versions-fiches");
  await followers.getByRole("link", { name: "Brasserie du Quai" }).click();

  const card = page.getByRole("region", { name: "Installation", exact: true });
  const at = card.locator("[aria-current=step]");
  await expect(card.getByText("Version 1", { exact: true })).toBeVisible(SLOW);
  await shot(page, "deplacer-fiche");
  await card.getByRole("button", { name: "Déplacer vers la version 2" }).click();
  const moving = page.getByRole("dialog", { name: "Déplacer Brasserie du Quai vers la version 2" });
  await expect(moving).toContainText("En cours (version 1)", SLOW);
  const to = moving.getByLabel("Nouvelle étape");
  await expect(to).toHaveValue("running");
  await to.selectOption("Clôturé");
  await expect(moving.getByRole("status")).toHaveText("Cette étape termine le workflow.");
  await to.selectOption("En cours");
  await moving.getByRole("button", { name: "Déplacer la fiche" }).click();
  await expect(moving.getByLabel("Raison", { exact: true })).toHaveAttribute("aria-invalid", "true");
  await moving.getByLabel("Raison", { exact: true }).fill("Condition impossible à remplir");
  await shot(page, "deplacer-fenetre");
  await moving.getByRole("button", { name: "Déplacer la fiche" }).click();
  await expect(moving).toHaveCount(0, SLOW);
  await expect(card.getByRole("button", { name: "Contrôler", exact: true })).toBeVisible(SLOW);
  await expect(at).toHaveText("En cours");
  await expect(card.getByRole("button", { name: /^Déplacer/ })).toHaveCount(0);

  // What was filled in at the step that is gone is still there.
  const former = card.getByRole("list", { name: "Étapes passées dans une ancienne version" });
  await former.getByRole("button", { name: "Voir l'étape « À préparer »" }).click();
  await expect(card.getByRole("region", { name: /À préparer/ })).toContainText("D-7", SLOW);
  await shot(page, "deplacer-apres");
  const line = page.getByText("a déplacé « Installation » de la version 1 à la version 2");
  await expect(line).toBeVisible(SLOW);
  await expect(page.getByText("Étape « En cours » conservée")).toBeVisible();
  await expect(page.getByText("Raison : Condition impossible à remplir")).toBeVisible();
  await line.scrollIntoViewIfNeeded();
  await shot(page, "deplacer-historique");

  // No action was done again: there are still the tickets of both records, two each.
  const tickets = await claire<{ items: object[] }>(copy.id, "GET", TICKETS);
  expect(tickets.items).toHaveLength(4);
  expect(failures).toEqual([]);
});
