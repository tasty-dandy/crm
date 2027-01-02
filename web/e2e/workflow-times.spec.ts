import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3180";
const HOME = `http://${ADDRESS}`;

if (process.env["SHOTS"]) {
  test.use({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 2 });
}

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_times", ADDRESS, {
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

test("a list and a record tell how long it has been at its step", async ({ browser }) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const module = { key: "sales", labels: labels("Ventes"), descriptions: {}, needs: ["base"] };
  await inCopy("POST", "/schemas/modules", module);
  const { id } = await inCopy<{ id: string }>("POST", "/workflows/sales", {
    key: "deal",
    labels: labels("Affaire"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        {
          key: "quote",
          labels: labels("Devis"),
          transitions: [{ button: { labels: labels("Signer") }, to: "won" }],
        },
        {
          key: "won",
          labels: labels("Signature"),
          transitions: [{ button: { labels: labels("Revoir") }, to: "quote" }],
        },
      ],
    },
  });
  const recette = `${HOME}/${all.copy.slug}`;
  const page = await pageOf(browser, all.token);
  page.setDefaultTimeout(30_000);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  // The setting of a step.
  await page.goto(`${recette}/objets/workflows/${id}`);
  await listed(page);
  const grid = page.locator(".pg");
  const steps = page.getByRole("list", { name: "Étapes" });
  await steps.getByRole("button", { name: /^Devis/ }).click();
  const normal = grid.getByLabel("Normal jusqu'à");
  await expect(grid).toContainText("Au-delà, la fiche est signalée.");
  await normal.fill("5");
  await normal.press("Tab");
  await expect(steps).toContainText("normal jusqu'à 5 jours");
  await shot(page, "1-setting");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();

  // A guard about a time is told in words.
  await inCopy("POST", "/guards", {
    labels: labels("Devis qui traîne"),
    object: "account",
    definition: {
      matching: "all",
      conditions: [{ type: "field", field: "workflow.sales.deal.since", is: "above", value: 7 }],
    },
  });
  await page.goto(`${recette}/objets/guards`);
  await page.getByText("Devis qui traîne").first().click();
  await expect(page.getByText(/plus de/).first()).toBeVisible();
  await shot(page, "2-guard");
  await inCopy("POST", "/environments/batch/close", { name: "Affaires" });

  const { id: quai } = await inCopy<{ id: string }>("POST", "/accounts", {
    name: "Brasserie du Quai",
    status: "customer",
    extended: {},
  });
  await page.goto(`${recette}/comptes/${quai}`);
  const card = page.getByRole("region", { name: "Affaire", exact: true });
  await card.getByRole("button", { name: "Signer" }).click();
  await card.getByRole("button", { name: "Revoir" }).click();
  const times = card.getByRole("table", { name: "Temps passé à chaque étape" });
  await expect(times.getByRole("row", { name: /Devis/ })).toContainText("moins d'une minute");
  await expect(times.getByRole("row", { name: /Devis/ }).getByRole("cell").last()).toHaveText("2");
  await expect(times.getByRole("row", { name: /Signature/ })).toContainText("moins d'une minute");
  await shot(page, "3-record");

  await page.goto(`${recette}/comptes`);
  const line = page.getByRole("row", { name: /Brasserie du Quai/ });
  await expect(line).toContainText("Devis");
  await expect(line).toContainText("moins d'une minute");
  await page.getByLabel("Étape", { exact: true }).selectOption("Signature");
  await expect(line).toHaveCount(0);
  await page.getByLabel("Étape", { exact: true }).selectOption("Devis");
  await expect(line).toBeVisible();
  const sort = page.getByLabel("Trier", { exact: true });
  await sort.selectOption("À cette étape depuis – le plus long d'abord");
  await expect(line).toBeVisible();
  await shot(page, "4-list");
  expect(failures).toEqual([]);
});
