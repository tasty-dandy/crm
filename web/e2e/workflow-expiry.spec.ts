import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { listed } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3199";
const HOME = `http://${ADDRESS}`;

if (process.env["SHOTS"]) {
  test.use({ viewport: { width: 1440, height: 1000 }, deviceScaleFactor: 2 });
}

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_expiry", ADDRESS, {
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

test("a step expires after some days, and the record tells when", async ({ browser }) => {
  test.setTimeout(180_000);
  const all = await norelia();
  const inCopy = <T>(method: string, path: string, body?: unknown) =>
    all.claire<T>(all.copy.id, method, path, body);
  await inCopy("POST", "/environments/batch");
  const module = { key: "support", labels: labels("Support"), descriptions: {}, needs: ["base"] };
  await inCopy("POST", "/schemas/modules", module);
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
          transitions: [{ button: { labels: labels("Reprendre") }, to: "closed" }],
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
  await steps.getByRole("button", { name: /^En attente/ }).click();
  const after = grid.getByLabel("Cette étape expire après");
  await expect(grid).toContainText("Vide : elle n'expire jamais.");
  await after.fill("15");
  await after.press("Tab");
  await expect(steps).toContainText("expire après 15 jours");
  const goesTo = grid.getByLabel("Aller à", { exact: true });
  await expect(goesTo.locator("option", { hasText: "En attente" })).toHaveCount(0);

  // Without where to go, or with a time that makes no sense, the field says why.
  await save.click();
  await expect(goesTo).toHaveAttribute("aria-invalid", "true");
  await goesTo.selectOption("Fermé");
  await after.fill("0");
  await after.press("Tab");
  await save.click();
  await expect(after).toHaveAttribute("aria-invalid", "true");
  await shot(page, "1-refuse");
  await after.fill("15");
  await after.press("Tab");
  await expect(steps).toContainText("L'étape expire toujours → Fermé");
  await shot(page, "2-reglage");
  await save.click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await inCopy("POST", "/environments/batch/close", { name: "Suivi" });

  const quai = await inCopy<{ id: string }>("POST", "/accounts", {
    name: "Brasserie du Quai",
    status: "customer",
    extended: {},
  });
  await page.goto(`${recette}/comptes/${quai.id}`);
  const card = page.getByRole("region", { name: "Suivi", exact: true });
  await expect(card).toContainText("La fiche ira alors à « Fermé ».");
  await shot(page, "3-sur-la-fiche");
  await page.goto(`${recette}/reglages/evenements/a-venir`);
  await expect(page.getByText("Expiration d'une étape du workflow « Suivi »").first()).toBeVisible();
  await shot(page, "4-a-venir");

  await page.goto(`${recette}/comptes/${quai.id}`);
  await card.getByRole("button", { name: "Reprendre" }).click();
  await expect(card).toContainText("Fini");
  await expect(card).not.toContainText("expire");
  expect(failures).toEqual([]);
});
