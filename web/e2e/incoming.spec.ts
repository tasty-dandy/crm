/** What a webhook service receives: from its address and its secret to the journal. */
import { createHmac } from "node:crypto";
import { expect as base, type Page, test } from "@playwright/test";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3157";
const HOME = `http://${ADDRESS}`;
const SECRET = "un secret que seule la boutique connaît";
const expect = base.configure({ timeout: 15_000 });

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
    Ligne:
      type: object
      required: [article]
      properties:
        article: { type: string }
        quantite: { type: number }
`;
const ORDER = {
  _type: "commande.creee",
  numero: "C-2026-118",
  date: "2026-12-30T10:42:00+01:00",
  client: { nom: "Brasserie du Port", email: "contact@brasserie-du-port.example" },
  lignes: [{ article: "Verre à bière 50 cl", quantite: 24 }],
};

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const here = (page: Page) => page.getByRole("region", { name: "Adresse de cet environnement" });

/** The pictures of the finished screens, when someone wants them. */
const folder = process.env["SHOTS"];
test.use({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: folder ? 2 : 1, actionTimeout: 20_000 });
async function shot(page: Page, name: string) {
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
}

test.describe("another program sends to the company", () => {
  let stop: () => void;
  let git: Awaited<ReturnType<typeof startGit>>;
  test.beforeAll(async () => {
    git = await startGit();
    stop = await startEmpty("incoming", ADDRESS, {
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

  /** As the service asks: the time, a dot, then the message, all signed. */
  async function send(address: string, message: object | string, secret = SECRET): Promise<number> {
    const body = typeof message === "string" ? message : JSON.stringify(message);
    const time = String(Math.floor(Date.now() / 1000));
    const signature = createHmac("sha256", secret).update(`${time}.${body}`).digest("hex");
    const headers = { "x-signature": `sha256=${signature}`, "x-timestamp": time };
    return (await fetch(address, { method: "POST", headers, body })).status;
  }

  test("from the address to the journal", async ({ browser }) => {
    test.slow();
    const { claire, copy, token } = await norelia();
    await claire(copy.id, "POST", "/environments/batch");
    const file = { name: "boutique.yaml", text: SHOP };
    const contract = await claire<{ id: string }>(copy.id, "POST", "/webhooks/contracts", file);
    const page = await pageOf(browser, token);
    const open = (path: string) => page.goto(`${HOME}/${copy.slug}/reglages/${path}`);
    await open("services-webhook/nouveau");
    await page.getByLabel("Nom du service").fill("Boutique en ligne");
    await page.getByLabel("Contrats entrants").check();
    await page.getByLabel("Contrat", { exact: true }).selectOption(contract.id);
    await page.getByLabel("Exposer commande.creee").check();
    await page.getByLabel("Exposer client.modifie").check();

    // How its messages are signed, and what the CRM refuses to save.
    await expect(page.getByLabel("Nom du champ")).toHaveValue("_type");
    await page.getByLabel(/^Expéditeur/).fill("Boutique de Paris");
    await button(page, "Enregistrer").click();
    await expect(page.getByText(/Cette clé peut avoir des lettres minuscules/)).toBeVisible();
    await page.getByLabel(/^Expéditeur/).fill("boutique-paris");
    await page.getByLabel("Méthode lue dans").selectOption("header");
    await expect(page.getByLabel("Nom de l'en-tête")).toHaveValue("");
    await expect(page.getByText(/La signature ne protège pas les en-têtes/)).toBeVisible();
    await page.getByLabel("Méthode lue dans").selectOption("field");
    await page.getByLabel("Algorithme").selectOption("sha1");
    await expect(page.getByText(/SHA-1 est un algorithme faible/)).toBeVisible();
    await page.getByLabel("Algorithme").selectOption("sha256");
    await page.getByLabel(/^Préfixe/).fill("sha256=");
    await page.getByLabel("Ce qui est signé").selectOption("timestamp_body");
    await expect(page.getByLabel("En-tête de l'horodatage")).toHaveValue("X-Timestamp");
    await button(page, "Enregistrer").click();

    // Nothing comes in without a secret, that is then never shown.
    await expect(here(page)).toContainText("Aucun secret enregistré");
    await expect(here(page)).toContainText("Vous êtes dans un environnement de test.");
    await expect(page.getByLabel("Identifiant du contrat")).toHaveValue("boutique-en-ligne");
    const address = await page.getByLabel("Adresse de réception").inputValue();
    expect(address).toContain(`${HOME}/api/incoming/webhooks/whk_`);
    await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
    await button(page, "Copier").click();
    await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe(address);
    expect(await send(address, ORDER)).toBe(401);
    await button(page, "Enregistrer le secret").click();
    const asked = page.getByRole("dialog");
    await expect(asked.getByLabel("Secret")).toBeFocused();
    await page.keyboard.type("court");
    await page.keyboard.press("Enter");
    await expect(asked.getByText(/Trop court\s: 16 caractères au minimum/)).toBeVisible();
    await asked.getByLabel("Secret").fill(SECRET);
    await shot(page, "2-secret");
    await page.keyboard.press("Enter");
    await expect(asked).toHaveCount(0);
    await expect(here(page)).toContainText(/Enregistré\s: /);
    await expect(button(page, "Remplacer")).toBeVisible();
    expect(await page.content()).not.toContain(SECRET);

    // What is good, what is wrong in it, and what proves nothing.
    expect(await send(address, ORDER)).toBe(200);
    const { numero: _, ...without } = ORDER;
    const wrong = { ...without, lignes: [{ article: "Plateau rond", quantite: "douze" }] };
    expect(await send(address, wrong)).toBe(200);
    expect(await send(address, { _type: "commande.perdue" })).toBe(200);
    expect(await send(address, { _type: "commande.annulee", motif: "Doublon" })).toBe(422);
    expect(await send(address, ORDER, "the secret of someone else")).toBe(401);
    await page.reload();
    await expect(here(page)).toContainText(
      /3 messages refusés aujourd'hui, le dernier à .+ Raison du dernier refus\s: signature ou clé fausse/,
    );
    await shot(page, "1-service");

    await open("evenements?objet=incoming");
    const rows = page.getByRole("main").getByRole("listitem");
    const good = rows.filter({ hasText: /Message reçu\s: commande\.creee/ });
    await expect(good).toHaveCount(2);
    await expect(rows.filter({ hasText: "méthode inconnue" })).toContainText("En erreur");
    await expect(good.first()).toContainText("Données opérationnelles entrantes");
    await expect(good.first()).toContainText("boutique-paris");
    await shot(page, "3-journal");
    await page.getByLabel("Méthode", { exact: true }).selectOption("commande.creee");
    await expect(rows.filter({ hasText: "méthode inconnue" })).toHaveCount(0);
    await page.getByLabel("Expéditeur", { exact: true }).selectOption("boutique-paris");
    await page.getByLabel("Contrat", { exact: true }).selectOption("boutique-en-ligne");
    await page.getByLabel("Version", { exact: true }).selectOption("v1");
    await expect(good).toHaveCount(2);
    await good.first().getByRole("button").click();
    await expect(good.first()).toContainText(/Champs obligatoires absents\s: numero\./);
    await expect(good.first()).toContainText(/Champs d'un autre type .+ lignes\[0\]\.quantite\./);
    await expect(good.first()).toContainText('"_contract_id": "boutique-en-ligne"');
    await shot(page, "4-journal-erreur");
    await page.getByLabel("Objet", { exact: true }).selectOption("account");
    await expect(page.getByLabel("Méthode", { exact: true })).toHaveCount(0);
    expect(page.url()).not.toContain("methode");

    // The methods are in the catalogue, as the contract says, without anything else to do.
    await open("evenements/possibles");
    await page.getByRole("searchbox").fill("boutique");
    const card = page.getByRole("region", { name: "Boutique en ligne" });
    await expect(card).toContainText("incoming.boutique-en-ligne/v1/client.modifie");
    await expect(card).not.toContainText("commande.annulee");
    await card.getByRole("button", { name: /commande\.creee/ }).click();
    await expect(card.getByRole("row").filter({ hasText: "client.email" })).toContainText("e-mail");
    await expect(card.getByRole("row").filter({ hasText: "_integrated_at" })).toBeVisible();
    await expect(card).toContainText('"numero": "C-2026-118"');
    await shot(page, "5-catalogue");
    await card.getByRole("link", { name: /2 ces 30 jours/ }).click();
    await expect(good).toHaveCount(2);

    // On a phone.
    await page.setViewportSize({ width: 375, height: 800 });
    const over = () =>
      page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    await good.first().getByRole("button").click();
    await expect(good.first()).toContainText("Pourquoi il est en erreur");
    expect(await over()).toBe(0);
    await shot(page, "7-journal-telephone");
    await open("services-webhook");
    await page.getByRole("link", { name: "Boutique en ligne" }).click();
    await expect(page.getByLabel("Adresse de réception")).toHaveValue(address);
    expect(await over()).toBe(0);
    await shot(page, "6-service-telephone");

    // With a key instead, the former secret is of no use.
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.getByLabel(/^Clé d'API/).check();
    await expect(page.getByLabel("En-tête de la clé")).toHaveValue("Authorization");
    await expect(page.getByText(/Moins sûre qu'une signature/)).toBeVisible();
    await button(page, "Enregistrer").click();
    await page.getByRole("link", { name: "Boutique en ligne" }).click();
    await expect(here(page)).toContainText("La preuve d'identité a changé");
    await button(page, "Enregistrer la clé d'API").click();
    await asked.getByLabel("Clé d'API").fill("cle-de-la-boutique-2027");
    await asked.getByRole("button", { name: "Enregistrer" }).click();
    await expect(here(page)).toContainText(/Enregistrée\s: /);
    const bearer = { authorization: "Bearer cle-de-la-boutique-2027" };
    const sent = { method: "POST", headers: bearer, body: JSON.stringify(ORDER) };
    expect((await fetch(address, sent)).status).toBe(200);
    await shot(page, "8-service-cle");
    await page.context().close();
  });
});
