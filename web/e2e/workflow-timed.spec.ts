import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3201";
const HOME = `http://${ADDRESS}`;

if (process.env["SHOTS"]) {
  test.use({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 2 });
}

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_timed", ADDRESS, {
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
const shot = async (page: Page, name: string) => {
  if (!process.env["SHOTS"]) return;
  await page.screenshot({ path: `${process.env["SHOTS"]}/${name}.png`, fullPage: true });
};

test("a step does something some days later, as long as the record is there", async ({ browser }) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await inCopy("POST", "/schemas/modules", module);
  const client = { type: "field", field: "status", is: "is", value: "customer" };
  await inCopy("POST", "/guards", {
    labels: labels("Client prioritaire"),
    object: "account",
    definition: { matching: "all", conditions: [client] },
  });
  const rename = (key: string, days: number) => ({
    key,
    service: "crm:fill_field",
    context: { object: "account", field: "name" },
    guard: "client_prioritaire",
    after: { amount: days, unit: "day" },
    values: {
      record: { mode: "link", source: "record" },
      value: { mode: "constant", value: "Brasserie" },
    },
  });
  const { id } = await inCopy<{ id: string }>("POST", "/workflows/support", {
    key: "follow_up",
    labels: labels("Suivi"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        {
          key: "waiting",
          labels: labels("En attente"),
          timed_actions: [rename("rename", 5)],
          transitions: [{ button: { labels: labels("Reprendre") }, to: "closed" }],
          expiration: { after: { amount: 15, unit: "day" }, to: "closed" },
        },
        { key: "closed", labels: labels("Fermé"), transitions: [] },
      ],
    },
  });
  const recette = `${HOME}/${all.copy.slug}`;
  const page = await pageOf(browser, all.token);
  page.setDefaultTimeout(30_000);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  await page.goto(`${recette}/objets/workflows/${id}`);
  await listed(page);
  const grid = page.locator(".pg");
  const steps = page.getByRole("list", { name: "Étapes" });
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  await expect(steps).toContainText("Après 5 jours · Remplir « Nom » · si « Client prioritaire »");
  await steps.getByRole("button", { name: /^En attente/ }).click();
  await expect(grid).toContainText("Supprimées si la fiche sort de l'étape.");

  // Another one, sooner: it is told first.
  const adds = grid.getByRole("button", { name: "+ Ajouter une action" });
  await expect(adds).toHaveCount(3);
  await adds.nth(1).click();
  await grid.getByRole("button", { name: /^Créer une fiche/ }).click();
  await grid.getByLabel("Objet").selectOption({ label: "Contact" });
  const after = grid.getByLabel("Après", { exact: true });
  await after.fill("20");
  await after.press("Tab");
  const lastName = page.getByRole("group", { name: "Nom", exact: true });
  await lastName.getByLabel("D'où vient sa valeur").selectOption("Valeur fixe");
  await lastName.getByRole("textbox").fill("Relance");
  await save.click();
  await expect(after).toHaveAttribute("aria-invalid", "true");
  await expect(grid).toContainText("L'étape expire avant");
  await shot(page, "1-refuse");
  await after.fill("3");
  await after.press("Tab");
  await expect(steps).toContainText(/Après 3 jours · Créer une fiche.*Après 5 jours/s);
  await shot(page, "2-reglage");
  await save.click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await page.reload();
  await listed(page);
  await steps.getByRole("button", { name: /^En attente/ }).click();
  await shot(page, "3-etape");
  await inCopy("POST", "/environments/batch/close", { name: "Suivi" });

  const quai = await inCopy<{ id: string }>("POST", "/accounts", {
    name: "Brasserie du Quai",
    status: "customer",
    extended: {},
  });
  await page.goto(`${recette}/comptes/${quai.id}`);
  const card = page.getByRole("region", { name: "Suivi", exact: true });
  const planned = card.getByRole("list", { name: "À venir à cette étape" }).getByRole("listitem");
  await expect(planned).toHaveCount(3);
  await expect(planned.nth(0)).toContainText("Créer une fiche : Contact");
  await expect(planned.nth(1)).toContainText("Remplir « Nom » · si « Client prioritaire »");
  await expect(planned.nth(2)).toContainText("L'étape expire, vers « Fermé »");
  await shot(page, "4-sur-la-fiche");
  await page.goto(`${recette}/reglages/evenements/a-venir`);
  await expect(page.getByText("Action programmée du workflow « Suivi »").first()).toBeVisible();
  await shot(page, "5-a-venir");

  await page.goto(`${recette}/comptes/${quai.id}`);
  await card.getByRole("button", { name: "Reprendre" }).click();
  await expect(card).toContainText("Fini");
  await expect(planned).toHaveCount(0);
  await expect(page.getByText("2 actions programmées supprimées").first()).toBeVisible();
  await shot(page, "6-historique");
  expect(failures).toEqual([]);
});
