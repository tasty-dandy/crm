/** A service written in Rust: taken from a registry, tried, used by a workflow, then another version. */
import { expect as base, type Page, test } from "@playwright/test";
import { listed, opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startRegistry } from "./registry.ts";
import { rustFile } from "./rust.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3109";
const HOME = `http://${ADDRESS}`;
const PACKAGE = "exemple/calcul-prix";
const expect = base.configure({ timeout: 15_000 });

const fr = (text: string) => ({ fr: text });
const QUANTITY = { key: "quantity", label: fr("Quantité"), type: "number", required: true };
const COUNTRY = { key: "country", label: fr("Pays"), type: "text", required: false };
const TOTAL = { key: "total", label: fr("Prix total"), type: "amount", required: true };
const DISCOUNT = { key: "discount", label: fr("Remise appliquée"), type: "amount", required: false };

/** « Calculer un prix », that always gives the same one. */
function price(inputs: object[], outputs: { key: string }[]) {
  const given: Record<string, string> = { total: "432.00", discount: "48.00" };
  const ok = Object.fromEntries(outputs.map(({ key }) => [key, given[key]]));
  const service = { key: "price", label: fr("Calculer un prix"), inputs, outputs, refusals: [] };
  return rustFile({ format: 1, services: [service] }, { ok });
}

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 10_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

let stop: () => Promise<void>;
let git: Awaited<ReturnType<typeof startGit>>;
let registry: Awaited<ReturnType<typeof startRegistry>>;
test.beforeAll(async () => {
  git = await startGit();
  registry = await startRegistry();
  stop = await startEmpty("rust_services", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    CRM_REGISTRY_ALLOW_PRIVATE_NETWORK: "true",
  });
});
test.afterAll(async () => {
  await stop();
  git.stop();
  registry.stop();
});

test("a service in Rust, from its registry to another version", async ({ browser }) => {
  test.slow();
  const { norelia, pageOf } = copiesOn(HOME, () => git);
  const { claire, copy, token } = await norelia();
  const ask = <T>(method: string, path: string, body?: unknown) => claire<T>(copy.id, method, path, body);
  await ask("POST", "/environments/batch");
  await ask("POST", "/schemas/modules", { key: "sales", labels: fr("Ventes"), descriptions: {}, needs: [] });
  const order = { key: "order", labels: fr("Commande"), plurals: fr("Commandes") };
  await ask("POST", "/schemas/modules/sales/objects", order);
  const { id: table } = await ask<{ id: string }>("PUT", "/schemas/tables/m_sales.order");
  const total = { key: "total", labels: fr("Total"), type: "number", multiple: false };
  await ask("POST", `/schemas/${table}/fields`, total);

  const page = await pageOf(browser, token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));
  const site = `${HOME}/${copy.slug}`;
  const create = `${site}/objets/services/nouveau?module=sales`;

  // Nothing comes from a registry that nobody allowed.
  await page.goto(create);
  await page.getByRole("radio", { name: /^Service en Rust/ }).check();
  await expect(page.getByText("Aucun registre n'est autorisé.")).toBeVisible();
  await claire("", "POST", "/auth/registries", { name: "Nos services", address: registry.address, access: null });

  await page.reload();
  await page.getByRole("radio", { name: /^Service en Rust/ }).check();
  await page.getByLabel("Paquet").fill("exemple/inconnu");
  await button(page, "Voir les versions").click();
  await expect(page.getByText("Ce paquet ou cette version n'existe pas dans le registre.")).toBeVisible();
  registry.publish(PACKAGE, "1.3.0", Buffer.from("autre chose"));
  registry.publish(PACKAGE, "1.4.0", price([QUANTITY], [TOTAL, DISCOUNT]));
  await page.getByLabel("Paquet").fill(PACKAGE);
  await button(page, "Voir les versions").click();
  const told = page.getByRole("region", { name: "Ce que le fichier dit de lui-même." });
  await expect(told).toContainText("Quantité");
  await page.getByLabel("Version", { exact: true }).selectOption("1.3.0");
  await expect(page.getByText("Ce paquet ne contient pas un service du CRM.")).toBeVisible();
  await page.getByLabel("Version", { exact: true }).selectOption("1.4.0");
  await expect(told).toContainText("Remise appliquée");
  await shot(page, "1-add");
  await button(page, "Ajouter le service").click();

  await expect(page).toHaveURL(/\/objets\/services-rust\/[0-9a-f-]{36}/);
  await expect(page.getByText("Le service est ajouté.")).toBeVisible();
  const trial = page.getByRole("region", { name: "L'essayer" });
  await trial.getByRole("button").click();
  await expect(trial).toContainText("À remplir.");
  await trial.getByLabel("Quantité").fill("10");
  await trial.getByRole("button").click();
  await expect(trial).toContainText(/Prix total 432,00 · Remise appliquée 48,00 · \d+\sms/);
  await shot(page, "2-tried");
  const address = page.url();

  // A workflow works out the price, then fills a field with it.
  const launch = { button: { labels: fr("Lancer") }, to: "running" };
  await ask("POST", "/workflows/sales", {
    key: "quote",
    labels: fr("Devis"),
    object: "m_sales:order",
    definition: {
      starts: [{ event: "m_sales:order.created" }],
      steps: [
        { key: "ready", labels: fr("À préparer"), transitions: [launch] },
        {
          key: "running",
          labels: fr("En cours"),
          transitions: [],
          actions: [
            {
              key: "price",
              service: "m_sales.rust:price",
              context: {},
              values: { quantity: { mode: "constant", value: 10 } },
            },
          ],
        },
      ],
    },
  });
  await page.goto(`${site}/objets/nos-modules/sales`);
  await (await opened(page, "Workflows")).getByRole("link", { name: "Devis", exact: true }).click();
  await listed(page);
  const running = page.getByRole("list", { name: "Étapes" }).getByRole("button", { name: /^En cours/ });
  await expect(running).toContainText("Calculer un prix");
  await running.click();
  await button(page, "+ Ajouter une action").click();
  const grid = page.locator(".pg");
  await grid.getByRole("button", { name: /^Remplir un champ/ }).click();
  await grid.getByLabel("Champ à remplir").selectOption("Total");
  const filled = page.getByRole("region", { name: "Ce que l'action remplit" });
  const value = filled.getByRole("group", { name: "Total", exact: true });
  await value.getByLabel("D'où vient sa valeur").selectOption("Copiée d'une fiche");
  await value.getByLabel("Champ à copier").selectOption("Prix total");
  await shot(page, "3-workflow");
  await button(page, "Enregistrer").click();
  await expect(grid.getByText("Modifications enregistrées.")).toBeVisible();

  // An order gets its price where the service is, not once everything is done.
  const { id: made } = await ask<{ id: string }>("POST", "/records/sales/order", { name: "Commande 1" });
  await page.goto(`${site}/fiches/sales/order/${made}`);
  await button(page, "Lancer").click();
  await expect(page.getByText(/a calculé \(version 1\.4\.0\)/).first()).toBeVisible();
  await expect(page.getByText("432", { exact: true }).first()).toBeVisible();
  await shot(page, "5-record");
  await page.goto(address);
  await expect(page.locator(".pg").getByRole("link", { name: "Devis" })).toBeVisible();

  // Another version does not give any more what nobody uses, and takes a country.
  registry.publish(PACKAGE, "1.5.0", price([QUANTITY, COUNTRY], [TOTAL]));
  await page.reload();
  await expect(page.getByText("La version 1.5.0 est sortie.")).toBeVisible();
  await button(page, "Voir ce qui change").click();
  const dialog = page.getByRole("dialog", { name: "Passer de 1.4.0 à 1.5.0 ?" });
  await expect(dialog).toContainText("Il reçoit aussi « Pays », facultatif");
  await expect(dialog).toContainText("Il ne rend plus « Remise appliquée »");
  await shot(page, "4-version");
  await dialog.getByRole("button", { name: "Changer de version" }).click();
  await expect(page.getByText("Le service est passé à la version 1.5.0.")).toBeVisible();
  await expect(page.getByText("La version 1.5.0 est sortie.")).toHaveCount(0);

  // The next one does not give any more what the workflow uses: it is refused, with who uses it.
  registry.publish(PACKAGE, "1.6.0", price([QUANTITY, COUNTRY], [DISCOUNT]));
  await page.reload();
  await button(page, "Voir ce qui change").click();
  const refused = page.getByRole("dialog", { name: "Passer de 1.5.0 à 1.6.0 ?" });
  await expect(refused).toContainText("Encore utilisé par");
  await expect(refused.getByRole("button", { name: "Changer de version" })).toHaveCount(0);
  await expect(refused.getByRole("link", { name: "Ouvrir « Devis »" })).toBeVisible();
  await shot(page, "6-refused");
  await refused.getByRole("button", { name: "Annuler" }).click();

  // It is used: it stays.
  await button(page, "Supprimer").click();
  const deletion = page.getByRole("dialog");
  await expect(deletion.getByRole("button", { name: /Supprimer/ })).toHaveCount(0);
  expect(failures).toEqual([]);
});
