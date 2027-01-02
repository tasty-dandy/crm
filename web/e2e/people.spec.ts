/** Someone asks not to be recognised any more. */
import { createHmac } from "node:crypto";
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3192";
const HOME = `http://${ADDRESS}`;
const SECRET = "the secret that the shop has";
const expect = base.configure({ timeout: 15_000 });

const SHOP = `openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
  commande.creee:
    post:
      requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } }
components:
  schemas:
    Commande:
      type: object
      properties:
        numero: { type: string }
        client: { $ref: "#/components/schemas/Client" }
        note: { type: string }
        facture: { $ref: "#/components/schemas/Client" }
    Client:
      type: object
      properties:
        nom: { type: string }
        email: { type: string, format: email }
`;
const ORDER = {
  _type: "commande.creee",
  numero: "C-2027-001",
  note: "Préparée pour julie",
  client: { nom: "Julie Lambert", email: "julie.lambert@port.example" },
  facture: { nom: "Paul Morvan", email: "paul.morvan@port.example" },
};

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png` });
}
const over = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

test.describe("someone is anonymised", () => {
  let stop: () => void;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeAll(async () => {
    git = await startGit();
    stop = await startEmpty("people", ADDRESS, {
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

  test("from the record to the messages received", async ({ browser }) => {
    test.slow();
    const company = await norelia();
    const { copy, token } = company;
    type Made = { id: string };
    const claire = <T = Made>(method: string, path: string, body?: unknown) =>
      company.claire<T>(copy.id, method, path, body);

    await claire("POST", "/environments/batch");
    const contract = await claire("POST", "/webhooks/contracts", { name: "boutique.yaml", text: SHOP });
    const service = await claire("POST", "/webhooks/services", {
      name: "Boutique en ligne",
      personal: { "#/components/schemas/Client": ["nom", "email"] },
      exposed: ["commande.creee"],
      source: { from: "space", contract_id: contract.id },
      reception: {
        method_source: "field",
        method_name: "_type",
        proof: {
          kind: "hmac",
          algorithm: "sha256",
          signed: "body",
          separator: ".",
          encoding: "hex",
          header: "X-Signature",
          prefix: "sha256=",
          timestamp_header: "X-Timestamp",
        },
      },
    });
    await claire("PUT", `/webhooks/services/${service.id}/secret`, { secret: SECRET });
    const properties = await claire("PUT", "/schemas/tables/contacts");
    for (const [key, name] of [
      ["birthday", "Anniversaire"],
      ["size", "Taille de tee-shirt"],
    ]) {
      const property = { key, labels: { fr: name }, type: "text", multiple: false };
      await claire("POST", `/schemas/${properties.id}/fields`, property);
    }

    // What tells who someone is: a new property does, until someone says that it does not.
    const page = await pageOf(browser, token);
    const open = (path: string) => page.goto(`${HOME}/${copy.slug}/${path}`);
    await open("objets/contact");
    await page.getByRole("button", { name: /^Taille de tee-shirt/ }).first().click();
    const personal = page.getByLabel("Donnée personnelle");
    await expect(personal).toHaveValue("true");
    await personal.selectOption("Non");
    await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
    await expect(page.getByText("Enregistré", { exact: false }).first()).toBeVisible();
    await page.reload();
    await expect(personal).toHaveValue("false");
    await shot(page, "1-property");
    // The CRM says it of the name, for good. Of the other fields, whoever arranges them does.
    await page.getByRole("button", { name: "Nom Texte RGPD", exact: true }).click();
    await expect(page.getByText("Posé par le module : cette marque ne se retire pas.")).toBeVisible();
    await expect(personal).toBeHidden();
    await shot(page, "1-by-module");
    await page.getByRole("button", { name: "Fonction Texte", exact: true }).click();
    await expect(personal).toHaveValue("false");
    await personal.selectOption("Oui");
    await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
    await expect(page.getByRole("button", { name: "Fonction Texte RGPD", exact: true })).toBeVisible();
    await page.reload();
    await expect(personal).toHaveValue("true");
    await shot(page, "1-supplied");
    const awa = await member(company, "Awa", ["contacts.read"]);
    await claire("POST", "/environments/batch/close", { name: "Boutique" });

    const account = await claire("POST", "/accounts", { name: "Brasserie du Port", status: "prospect" });
    const julie = await claire("POST", "/contacts", {
      contact: {
        first_name: "Julie",
        last_name: "Lambert",
        extended: { birthday: "Le 3 mars", size: "M" },
      },
      emails: [{ kind: "work", value: "julie.lambert@port.example" }],
      phones: [{ kind: "mobile", value: "06 12 34 56 78" }],
      account: { account_id: account.id, job_title: "Gérante" },
    });
    await claire("POST", "/contacts", {
      contact: { first_name: "Paul", last_name: "Morvan" },
      emails: [{ kind: "work", value: "paul.morvan@port.example" }],
    });
    const { token: key } = await claire<{ token: string }>("GET", `/webhooks/services/${service.id}/receiver`);
    const body = JSON.stringify(ORDER);
    const signature = `sha256=${createHmac("sha256", SECRET).update(body).digest("hex")}`;
    const sent = { method: "POST", headers: { "x-signature": signature }, body };
    expect((await fetch(`${HOME}/api/incoming/webhooks/${key}`, sent)).status).toBe(200);

    // Someone who does not administer the company sees why they cannot.
    const other = await pageOf(browser, awa);
    await other.goto(`${HOME}/${copy.slug}/contacts/${julie.id}`);
    await other.getByRole("button", { name: "Actions", exact: true }).click();
    await expect(other.getByRole("menuitem", { name: "Anonymiser" })).toBeDisabled();
    await shot(other, "2-not-allowed");
    await other.context().close();

    await open(`contacts/${julie.id}`);
    await page.getByRole("button", { name: "Actions", exact: true }).click();
    await shot(page, "3-menu");
    await page.getByRole("menuitem", { name: "Anonymiser" }).click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Anonymiser Julie Lambert ?");
    await expect(dialog).toContainText("1 message reçu parle aussi d'une autre personne.");
    await expect(dialog).toContainText("C'est définitif.");
    await shot(page, "4-asked");
    await page.setViewportSize({ width: 375, height: 800 });
    expect(await over(page)).toBe(0);
    await shot(page, "5-asked-phone");
    await page.setViewportSize({ width: 1280, height: 900 });
    const message = await dialog.getByRole("link", { name: "Le voir" }).getAttribute("href");
    await dialog.getByRole("button", { name: "Annuler" }).click();
    await expect(page.getByRole("heading", { name: "Julie Lambert" })).toBeVisible();

    await page.getByRole("button", { name: "Actions", exact: true }).click();
    await page.getByRole("menuitem", { name: "Anonymiser" }).click();
    await dialog.getByRole("button", { name: "Anonymiser" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByRole("heading", { name: "Personne anonymisée" })).toBeVisible();
    const main = page.getByRole("main");
    await expect(main).toContainText(/Anonymisée le \d+ \S+ \d{4} par Claire Morvan\. Cette fiche ne se modifie plus\./);
    await expect(main).toContainText("a anonymisé la personne");
    await expect(main).toContainText("Brasserie du Port");
    await expect(main).not.toContainText(/Julie|Lambert|06 12|3 mars|Gérante/);
    for (const name of ["Restaurer", "Modifier", "Archiver", "Actions", "Ajouter un e-mail"]) {
      await expect(page.getByRole("button", { name, exact: true })).toHaveCount(0);
      await expect(page.getByRole("link", { name, exact: true })).toHaveCount(0);
    }
    await shot(page, "6-anonymised");
    await page.setViewportSize({ width: 375, height: 800 });
    expect(await over(page)).toBe(0);
    await shot(page, "7-anonymised-phone");
    await page.setViewportSize({ width: 1280, height: 900 });

    await page.goto(`${HOME}${message}`);
    await expect(main).toContainText("C-2027-001");
    await expect(main).not.toContainText(/Julie|lambert|Paul|morvan@/);
    await shot(page, "8-message");
    await page.context().close();
  });
});
