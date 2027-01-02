/** The service of the CRM that finds addresses: while typing, by hand, then on the record. */
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, test } from "./company.ts";
import { opened } from "./families.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3241";
const HOME = `http://${ADDRESS}`;
const SLOW = { timeout: 30_000 };

const point = (type: string, name: string) => ({
  type: "Feature",
  geometry: { type: "Point", coordinates: [2.3308, 48.8693] },
  properties: { type, name, postcode: "75002", city: "Paris", score: 0.9 },
});
const PAIX = point("housenumber", "12 Rue de la Paix");
const site = { up: true, found: [PAIX], calls: [] as string[] };
const server = createServer((request, response) => {
  site.calls.push(request.url!);
  response.writeHead(site.up ? 200 : 503, { "content-type": "application/json" });
  response.end(JSON.stringify({ type: "FeatureCollection", features: site.found }));
});

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;

test.beforeAll(async () => {
  await new Promise<void>((listening) => server.listen(0, "127.0.0.1", listening));
  git = await startGit();
  stop = await startEmpty("address_check", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    CRM_ADDRESS_URL: `http://127.0.0.1:${(server.address() as AddressInfo).port}/`,
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  server.close();
  server.closeAllConnections();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

test("an address is found while typing, checked by hand, or kept as it is", async ({ browser }) => {
  test.slow();
  const { claire, production, copy, token } = await norelia();
  const { id } = await claire<{ id: string }>(production.id, "POST", "/accounts", {
    name: "Aciéries Durand",
    status: "customer",
  });
  const page = await pageOf(browser, token);
  await page.goto(`${HOME}/${production.slug}/comptes/${id}`);
  const add = page.getByRole("button", { name: "Ajouter une adresse" });
  const entry = page.getByRole("dialog");
  const line = entry.getByLabel("Adresse", { exact: true });
  const city = entry.getByLabel("Ville");
  const check = entry.getByRole("button", { name: "Valider l'adresse" });
  const save = entry.getByRole("button", { name: "Enregistrer l'adresse" });
  const proposals = entry.getByRole("list", { name: "Propositions" }).getByRole("button");
  const recognised = entry.getByText("Adresse reconnue.");
  const shot = async (name: string) => {
    const folder = process.env["CRM_SHOTS"];
    if (folder) await page.screenshot({ path: `${folder}/address-${name}.png` });
  };

  // While typing. France is already there.
  await add.click(SLOW);
  await expect(entry.getByLabel("Pays")).toHaveValue("FR");
  await line.pressSequentially("12 rue de la pai", { delay: 20 });
  await expect(proposals).toHaveText(["12 Rue de la Paix75002 Paris"]);
  await expect(entry.getByText("Source : Base Adresse Nationale")).toBeVisible();
  await shot("1-proposals");
  await proposals.click();
  await expect(line).toHaveValue("12 Rue de la Paix");
  await expect(city).toHaveValue("Paris");
  await expect(recognised).toBeVisible();
  await expect(check).toHaveCount(0);
  await shot("2-recognised");
  // Changed since, it is not the same one any more.
  await city.fill("Lyon");
  await expect(recognised).toHaveCount(0);
  await expect(check).toBeVisible();
  await city.fill("Paris");

  // Typed by hand, the button finds the same one, and writes it well.
  await line.fill("12 RUE DE LA PAIX");
  await check.click();
  await expect(recognised).toBeVisible();
  await expect(line).toHaveValue("12 Rue de la Paix");
  await save.click();
  await expect(entry).toBeHidden(SLOW);
  const verify = page.getByRole("button", { name: /^Vérifier l'adresse/ });
  await expect(page.getByText("Non vérifiée")).toHaveCount(0);

  // The street exists, and not the number: it is kept as it is, and told.
  site.found = [point("street", "Rue de la Paix")];
  await add.click();
  await line.fill("9999 rue de la paix");
  await city.fill("Paris");
  await check.click();
  await expect(entry.getByText(/^La rue existe, mais pas ce numéro\./)).toBeVisible();
  await expect(proposals).toHaveText(["9999 Rue de la Paix75002 Paris · numéro inconnu"]);
  await shot("3-number");
  await save.click();
  await expect(entry).toBeHidden(SLOW);
  await expect(page.getByText("Non vérifiée")).toHaveCount(1);
  await shot("4-record");

  // From the record, it opens with what is found. Without an answer, it is still saved.
  await verify.click();
  await expect(entry.getByText(/^La rue existe, mais pas ce numéro\./)).toBeVisible();
  site.found = [];
  await line.fill("12 rue des licornes");
  await check.click();
  await expect(entry.getByText(/^Adresse non reconnue\./)).toBeVisible();
  site.up = false;
  await line.fill("10 rue de la paix");
  await expect(entry.getByText(/^La recherche ne répond pas\./)).toBeVisible(SLOW);
  await save.click();
  await expect(entry).toBeHidden(SLOW);
  await expect(page.getByText("10 rue de la paix").first()).toBeVisible();
  site.up = true;

  // Abroad, nothing is looked for, nor told.
  const before = site.calls.length;
  await add.click();
  await entry.getByLabel("Pays").selectOption("BE");
  await line.fill("1 Grand-Place");
  await city.fill("Bruxelles");
  await expect(check).toHaveCount(0);
  await save.click();
  await expect(entry).toBeHidden(SLOW);
  await expect(page.getByText("Non vérifiée")).toHaveCount(1);
  expect(site.calls).toHaveLength(before);
  // Only addresses left.
  expect(site.calls.join(" ")).not.toContain("Durand");

  // A company that does without it says so in its modules.
  await page.goto(`${HOME}/${copy.slug}/objets/account`);
  const services = await opened(page, "Services");
  await expect(services.getByRole("listitem").filter({ hasText: "RNVP" })).toHaveText(
    "Base Adresse Nationale Validation d'adresse (RNVP) · Proposé par le CRM",
  );
  await expect(services.getByRole("link", { name: "Nouveau service" })).toHaveCount(0);
  await shot("6-base-module");
  await services.getByRole("link", { name: /^Base Adresse Nationale/ }).click();
  const choice = page.getByLabel("Service", { exact: true });
  await expect(choice).toHaveValue("crm:find_address", SLOW);
  await expect(page.locator(".pg").getByText("Validation d'adresse (RNVP)")).toBeVisible();
  await choice.scrollIntoViewIfNeeded();
  await shot("5-settings");
  await claire(copy.id, "POST", "/environments/batch");
  await claire(copy.id, "DELETE", "/services/fills/accounts.addresses");
  const made = await claire<{ id: string }>(copy.id, "POST", "/accounts", { name: "Bar", status: "customer" });
  await page.goto(`${HOME}/${copy.slug}/comptes/${made.id}`);
  await add.click(SLOW);
  await line.fill("12 rue de la paix");
  await expect(city).toBeVisible();
  await expect(check).toHaveCount(0);
  await page.close();
});
