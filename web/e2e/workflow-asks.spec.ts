import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3177";
const HOME = `http://${ADDRESS}`;
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let all: Awaited<ReturnType<typeof norelia>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_asks", ADDRESS, {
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

const { norelia, pageOf } = copiesOn(HOME, () => git);
const labels = (fr: string) => ({ fr });

test("a button asks why before the record goes on", async ({ browser }) => {
  test.setTimeout(240_000);
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "sales", labels: labels("Ventes"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  const schema = await claire<{ id: string }>(copy.id, "PUT", "/schemas/tables/accounts");
  for (const [key, name] of [["reason", "Motif"], ["rival", "Concurrent"]]) {
    const field = { key, type: "text", labels: labels(name!) };
    await claire(copy.id, "POST", `/schemas/${schema.id}/fields`, field);
  }
  await claire(copy.id, "POST", "/workflows/sales", {
    key: "sale",
    labels: labels("Vente"),
    object: "account",
    definition: {
      multiple: false,
      starts: [{ event: "account.created" }],
      steps: [
        {
          key: "open",
          labels: labels("Ouvert"),
          transitions: [{ button: { labels: labels("Perdre") }, to: "lost" }],
        },
        { key: "lost", labels: labels("Perdu"), transitions: [] },
      ],
    },
  });
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const recette = `${HOME}/${copy.slug}`;
  await page.goto(`${recette}/objets/nos-modules/sales`);
  const its = await opened(page, "Workflows");
  await its.getByRole("link", { name: "Vente", exact: true }).click(SLOW);
  await listed(page);

  // The button asks for two fields.
  const steps = page.getByRole("list", { name: "Étapes" });
  await steps.getByRole("button", { name: /Perdre/ }).first().click(SLOW);
  const asking = page.getByRole("region", { name: "Demander", exact: true });
  await asking.getByRole("button", { name: "Ajouter un champ" }).click(SLOW);
  await asking.getByLabel("Champ de la fiche").selectOption("Concurrent");
  await asking.getByLabel("Obligatoire").selectOption("Non");
  await asking.getByRole("button", { name: "Ajouter un champ" }).click();
  await asking.getByLabel("Champ de la fiche").nth(1).selectOption("Motif");
  await asking.getByRole("button", { name: "Monter : Motif" }).click();
  await expect(page.locator(".pg")).toContainText("2 champs");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.locator(".pg").getByText("Modifications enregistrées.")).toBeVisible();
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Vente" });

  const account = { name: "ACME", status: "prospect", extended: {} };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/accounts", account);
  await page.goto(`${recette}/comptes/${id}`);
  const card = page.getByRole("region", { name: "Vente", exact: true });
  const lose = card.getByRole("button", { name: "Perdre", exact: true });
  const dialog = page.getByRole("dialog", { name: "Perdre « ACME »" });
  await lose.click(SLOW);
  await dialog.getByRole("button", { name: "Annuler" }).click();
  await expect(card.locator("[aria-current=step]")).toHaveText("Ouvert");

  // Without what is required, it stays open with what was typed.
  await lose.click();
  await dialog.getByLabel(/^Concurrent/).fill("Quai");
  await dialog.getByRole("button", { name: "Perdre", exact: true }).click();
  await expect(dialog.getByLabel(/^Motif/)).toHaveAttribute("aria-invalid", "true");
  await expect(dialog.getByLabel(/^Concurrent/)).toHaveValue("Quai");
  await dialog.getByLabel(/^Motif/).fill("Trop cher");
  await dialog.getByRole("button", { name: "Perdre", exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(card.locator("[aria-current=step]")).toHaveText("Perdu");
  await expect(page.getByText("Motif : vide → Trop cher")).toBeVisible(SLOW);
  expect(failures).toEqual([]);
});
