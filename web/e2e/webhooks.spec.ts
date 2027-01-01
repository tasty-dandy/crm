/** What sends data to the company: its contracts, its methods and what is about people. */
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3155";
const HOME = `http://${ADDRESS}`;
const PATH = "reglages/services-webhook";

const SHOP = `openapi: 3.1.0
info: { title: Boutique, version: "4" }
webhooks:
  commande.creee:
    post:
      description: Envoie la commande avec toutes ses lignes.
      requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Commande" } } } }
  commande.annulee:
    post:
      requestBody:
        content:
          application/json:
            schema: { type: object, properties: { motif: { type: string } } }
  client.modifie:
    post:
      requestBody: { content: { application/json: { schema: { $ref: "#/components/schemas/Client" } } } }
components:
  schemas:
    Commande:
      type: object
      required: [numero, date]
      properties:
        numero: { type: string }
        date: { type: string, format: date-time }
        client: { $ref: "#/components/schemas/Client" }
        lignes: { type: array, items: { $ref: "#/components/schemas/Ligne" } }
    Client:
      type: object
      required: [nom]
      properties:
        nom: { type: string }
        email: { type: string, format: email }
        parrain: { $ref: "#/components/schemas/Client" }
    Ligne:
      type: object
      required: [article]
      properties:
        article: { type: string }
        quantite: { type: number }
`;

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const personal = (page: Page, what: string) =>
  page.getByRole("checkbox", { name: new RegExp(`^RGPD\\s: ${what.replace(/[[\]().]/g, "\\$&")}$`) });
const line = (page: Page, text: string) =>
  page.getByRole("row").filter({ has: page.getByRole("rowheader", { name: text, exact: true }) });
const deposit = (page: Page, name: string, text: string) =>
  page
    .locator("input[type=file]")
    .setInputFiles({ name, mimeType: "application/yaml", buffer: Buffer.from(text) });

test("a contract is put in the space, then a service exposes some of its methods", async ({
  page,
  company,
}) => {
  const claire = await company.admin();
  await claire.open(page, "reglages");
  await page.getByRole("link", { name: "Services webhook" }).click();
  await expect(page.getByRole("heading", { name: "Aucun service" })).toBeVisible();
  await expect(page.getByText("reçoit les données d'un autre logiciel")).toBeVisible();
  await page.getByRole("link", { name: "Ajouter un service" }).click();
  await page.getByLabel("Nom du service").fill("Boutique en ligne");
  await page.getByLabel("Contrats entrants").check();
  await expect(page.getByText("Aucun contrat pour l'instant.")).toBeVisible();

  // What says nothing useful is not kept.
  await deposit(page, "vide.yaml", "openapi: 3.1.0\npaths: {}\n");
  await expect(page.getByRole("alert")).toHaveText(
    /Ce contrat ne décrit aucun webhook\. Rien n'est enregistré\./,
  );
  await deposit(page, "casse.json", '{\n  "openapi" 1\n}');
  await expect(page.getByRole("alert")).toHaveText(/erreur à la ligne 2/);
  await deposit(page, "gros.yaml", "x".repeat(1024 * 1024 + 1));
  await expect(page.getByRole("alert")).toHaveText(/trop gros\s: 1 Mo au maximum/);
  await expect(page.getByLabel("Contrat", { exact: true })).toHaveCount(0);

  await deposit(page, "boutique.yaml", SHOP);
  await expect(page.getByRole("heading", { name: "Structure de commande.creee" })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByLabel("Contrat", { exact: true }).locator("option:checked")).toHaveText(
    "boutique.yaml",
  );
  await expect(page.getByText("Envoie la commande avec toutes ses lignes.")).toBeVisible();
  await expect(line(page, "numero")).toContainText("texteobligatoire");
  await expect(line(page, "date")).toContainText("date et heureobligatoire");
  await expect(line(page, "client.email")).toContainText("e-mailfacultatif");
  await expect(line(page, "lignes[ ].quantite")).toContainText("nombrefacultatif");
  await expect(page.getByText("Modèle Ligne (liste)")).toBeVisible();
  // It contains itself: told once.
  await expect(line(page, "client.parrain")).toContainText("comme Client");

  await expect(page.getByText("0 sur 3 exposée")).toBeVisible();
  await page.getByLabel("Exposer commande.creee").check();
  await page.getByLabel("Exposer client.modifie").check();
  await expect(page.getByText("2 sur 3 exposées")).toBeVisible();

  // A property marks its model, everywhere it is.
  await personal(page, "client.email").check();
  await expect(personal(page, "Modèle Client")).toBeChecked();
  await expect(page.getByText(/Le modèle Client sert aussi à client\.modifie/)).toBeVisible();
  await personal(page, "lignes[ ].article").check();
  await button(page, "Structure de client.modifie").click();
  await expect(personal(page, "email")).toBeChecked();
  await expect(personal(page, "nom")).not.toBeChecked();
  // A model alone is marked as a whole, and the screen says so.
  await button(page, "Structure de commande.annulee").click();
  await personal(page, "Message").check();
  await expect(page.getByText(/Tout ce modèle est traité comme personnel/)).toBeVisible();
  await personal(page, "motif").check();
  await expect(page.getByText(/Tout ce modèle est traité comme personnel/)).toHaveCount(0);

  await button(page, "Enregistrer").click();
  // It now has an address.
  await expect(page.getByLabel("Adresse de réception")).toHaveValue(/\/api\/incoming\/webhooks\//);
  await page.getByRole("link", { name: "Annuler" }).click();
  const row = page.getByRole("listitem").filter({ hasText: "Boutique en ligne" });
  await expect(row.first()).toContainText("2 méthodes exposées · boutique.yaml");
  await expect(page.getByText("Utilisé par Boutique en ligne")).toBeVisible();
  await page.getByRole("button", { name: /Supprimer «\sboutique\.yaml\s»/ }).click();
  await button(page, "Supprimer le contrat").click();
  await expect(page.getByRole("alert")).toHaveText(/utilisé par «\sBoutique en ligne\s»/);
  await button(page, "Annuler").click();

  // All of it is there again. Without its model, a property is not marked any more.
  await page.getByRole("link", { name: "Boutique en ligne" }).click();
  await expect(page.getByText("2 sur 3 exposées")).toBeVisible();
  await expect(personal(page, "client.email")).toBeChecked();
  await personal(page, "Modèle Client").click();
  const asked = page.getByRole("dialog");
  await expect(asked.getByRole("listitem")).toHaveText(["email"]);
  await asked.getByRole("button", { name: "Annuler" }).click();
  await expect(personal(page, "client.email")).toBeChecked();
  await personal(page, "Modèle Client").click();
  await asked.getByRole("button", { name: "Retirer les marques" }).click();
  await expect(personal(page, "client.email")).not.toBeChecked();
  await expect(personal(page, "Modèle Client")).not.toBeChecked();
  await expect(personal(page, "lignes[ ].article")).toBeChecked();
  await button(page, "Enregistrer").click();
  await expect(row.first()).toBeVisible();

  await page.getByRole("link", { name: "Boutique en ligne" }).click();
  await button(page, "Supprimer le service…").click();
  await button(page, "Supprimer le service").click();
  await expect(page.getByRole("heading", { name: "Aucun service" })).toBeVisible();
  await expect(page.getByText("Aucun service ne l'utilise")).toBeVisible();
});

test("a phone shows the structure without going over its edge", async ({ page, company }) => {
  const claire = await company.admin();
  const long = SHOP.replaceAll("article", "reference_interne_de_l_article_chez_le_fournisseur");
  const text = { name: "boutique.yaml", text: long };
  const { id } = await claire.api("POST", "/webhooks/contracts", text);
  const service = await claire.api("POST", "/webhooks/services", {
    name: "Boutique en ligne",
    source: { from: "space", contract_id: id },
    exposed: ["commande.creee"],
    personal: {},
    version: null,
  });
  await page.setViewportSize({ width: 360, height: 740 });
  await claire.open(page, `${PATH}/${service.id}`);
  await button(page, "Structure de client.modifie").click();
  await expect(page.getByRole("heading", { name: "Structure de client.modifie" })).toBeInViewport();
  await button(page, "Structure de commande.creee").click();
  const over = () =>
    page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect(await over()).toBe(0);
  // With the keyboard too.
  await personal(page, "numero").focus();
  await page.keyboard.press("Space");
  await expect(personal(page, "Modèle Commande")).toBeChecked();
});

test("only an administrator has this page", async ({ page, company }) => {
  const claire = await company.admin();
  const hugo = await company.member(claire, "Hugo", ["schemas.write", "schemas.create_modules"]);
  await hugo.open(page, PATH);
  await expect(page.getByText("Lecture seule.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Ajouter un service" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Contrats entrants" })).toHaveCount(0);
});

test.describe("at an address", () => {
  // A CRM of its own: the others do not contact this machine.
  let stop: () => void;
  let git: Awaited<ReturnType<typeof startGit>>;
  let published = SHOP;
  const site = createServer((request, response) => {
    if (request.url !== "/openapi.yaml") response.writeHead(404);
    response.end(request.url === "/openapi.yaml" ? published : "");
  });
  test.beforeAll(async () => {
    await new Promise<void>((ready) => site.listen(0, "127.0.0.1", ready));
    git = await startGit();
    stop = await startEmpty("webhooks", ADDRESS, {
      CRM_PUBLIC_URL: HOME,
      CRM_SECRET_KEY: "ab".repeat(32),
      CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    });
  });
  test.afterAll(() => {
    stop();
    git.stop();
    site.close();
  });
  const { norelia, pageOf } = copiesOn(HOME, () => git);

  test("the CRM keeps the contract as it was read", async ({ browser }) => {
    test.slow();
    const { claire, copy, token } = await norelia();
    await claire(copy.id, "POST", "/environments/batch");
    const page = await pageOf(browser, token);
    await page.goto(`${HOME}/${copy.slug}/${PATH}/nouveau`);
    const url = `http://127.0.0.1:${(site.address() as AddressInfo).port}/openapi.yaml`;
    const address = page.getByLabel("Adresse du contrat");
    await page.getByLabel("Nom du service").fill("Boutique en ligne");
    await address.fill("boutique");
    await button(page, "Lire le contrat").click();
    await expect(page.getByText(/Écrivez une adresse web complète/)).toBeVisible();
    await address.fill(url.replace("openapi", "rien"));
    await button(page, "Lire le contrat").click();
    await expect(page.getByRole("alert")).toHaveText(
      /Il n'y a rien à cette adresse\. Rien n'est enregistré\./,
    );
    // Nobody saves what they have not seen.
    await address.fill(url);
    await button(page, "Enregistrer").click();
    await expect(page.getByText("Lisez d'abord le contrat de cette adresse.")).toBeVisible();
    await address.press("Enter");
    await expect(page.getByText("0 sur 3 exposée")).toBeVisible();
    await page.getByLabel("Exposer commande.creee").check();
    await page.getByLabel("Exposer commande.annulee").check();
    await personal(page, "client.email").check();
    await button(page, "Enregistrer").click();
    await expect(page.getByLabel("Adresse de réception")).toBeVisible();
    await page.getByRole("link", { name: "Annuler" }).click();

    // Something else is published there: nothing moves here.
    published = SHOP.replaceAll("commande.annulee", "commande.rendue")
      .replaceAll("email", "courriel")
      .replace("numero: {", "_event_id: {");
    await page.getByRole("link", { name: "Boutique en ligne" }).click();
    await expect(page.getByText("2 sur 3 exposées")).toBeVisible();
    await expect(page.getByLabel("Exposer commande.annulee")).toBeChecked();
    await expect(personal(page, "client.email")).toBeChecked();
    // Until someone reads it again: the screen names what is gone.
    await button(page, "Lire le contrat").click();
    await expect(page.getByText(/n'a plus\s: commande\.annulee et Client\.email/)).toBeVisible();
    await expect(page.getByText("1 sur 3 exposée")).toBeVisible();
    await expect(page.getByText(/réservé au CRM/)).toContainText("_event_id (commande.creee)");
    await button(page, "Enregistrer").click();
    await expect(page.getByRole("listitem").filter({ hasText: "1 méthode exposée" })).toBeVisible();
    await page.context().close();
  });
});
