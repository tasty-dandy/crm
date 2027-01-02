import { expect, test } from "./company.ts";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3178";
const HOME = `http://${ADDRESS}`;
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let all: Awaited<ReturnType<typeof norelia>>;

test.beforeAll(async () => {
  git = await startGit();
  stop = await startEmpty("workflow_finds", ADDRESS, {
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
const copied = (source: string) => ({ mode: "copy", source });

test("a button finds the record that is there, or asks which one it is", async ({ browser }) => {
  test.setTimeout(100_000);
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const module = { key: "sales", labels: labels("Ventes"), descriptions: {}, needs: ["base"] };
  await claire(copy.id, "POST", "/schemas/modules", module);
  await claire(copy.id, "POST", "/schemas/tables/accounts/duplicate_rules", {
    key: "near",
    labels: labels("Noms proches"),
    fields: ["name"],
    loose: true,
    alike: { name: { level: "normal" } },
  });
  const create = (key: string, values: object) => ({
    key,
    service: "crm:create_record",
    context: { object: "account" },
    values: { status: { mode: "constant", value: "customer" }, ...values },
  });
  await claire(copy.id, "POST", "/workflows/sales", {
    key: "sale",
    labels: labels("Vente"),
    object: "contact",
    definition: {
      multiple: false,
      starts: [{ event: "contact.created" }],
      steps: [
        {
          key: "open",
          labels: labels("Ouvert"),
          transitions: [{ button: { labels: labels("Convertir") }, to: "won" }],
        },
        {
          key: "won",
          labels: labels("Gagné"),
          transitions: [],
          actions: [create("account", { name: copied("record.fields.last_name") })],
        },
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

  // The action looks for the account first. No exact rule can tell that it is the same one.
  const steps = page.getByRole("list", { name: "Étapes" });
  await steps.getByRole("button", { name: /Créer une fiche/ }).first().click(SLOW);
  const grid = page.locator(".pg");
  await grid.getByRole("button", { name: /Créer une fiche/ }).click(SLOW);
  await grid.getByLabel("Si elle existe déjà").selectOption("Retrouver ou créer", SLOW);
  await expect(grid).toContainText("aucune règle de doublon exacte");
  await expect(steps).toContainText("Retrouver ou créer une fiche");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Vente" });

  const account = { name: "Brasserie du Quai", status: "prospect" };
  await claire(copy.id, "POST", "/accounts", account);
  const contact = {
    contact: { last_name: "Brasserie du Quay", first_name: "Léa" },
    emails: [],
  };
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/contacts", contact);
  await page.goto(`${recette}/contacts/${id}`);
  const card = page.getByRole("region", { name: "Vente", exact: true });
  await card.getByRole("button", { name: "Convertir", exact: true }).click(SLOW);
  const dialog = page.getByRole("dialog", { name: /^Convertir/ });
  await expect(dialog).toContainText("Ressemble");
  await expect(dialog).toContainText("Brasserie du Quai");

  // They have to choose.
  const go = dialog.getByRole("button", { name: "Convertir", exact: true });
  await go.click();
  const choice = dialog.getByLabel(/^Ce qui va se passer pour/);
  await expect(choice).toHaveAttribute("aria-invalid", "true");
  await choice.selectOption("Utiliser « Brasserie du Quai »");
  await go.click();
  await expect(dialog).toBeHidden();
  await expect(card.locator("[aria-current=step]")).toHaveText("Gagné");
  await expect(page.getByText("Compte, fiche trouvée : Brasserie du Quai")).toBeVisible(SLOW);
  const { total } = await claire<{ total: number }>(copy.id, "GET", "/accounts?q=Brasserie");
  expect(total).toBe(1);
  expect(failures).toEqual([]);
});
