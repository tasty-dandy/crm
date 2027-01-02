import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: its key is common to all the companies.
const ADDRESS = "127.0.0.1:3156";
const HOME = `http://${ADDRESS}`;
const SLOW = { timeout: 30_000 };
const KEY = "the-key:fx";
const NAMES: Record<string, string> = {
  Opportunité: "Opportunity",
  Opportunités: "Opportunities",
  Devis: "Quote",
  Ventes: "Sales",
  Ticket: "Billet",
  Tickets: "Billets",
  Priorité: "Priority",
};

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let deepl: Server;
/** What was sent, in order. */
const sent: string[] = [];

test.beforeAll(async () => {
  deepl = createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => (body += chunk));
    request.on("end", () => {
      const answer = (status: number, content: unknown) =>
        response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(content));
      if (request.headers.authorization !== `DeepL-Auth-Key ${KEY}`) return answer(403, {});
      if (request.url === "/v2/usage") {
        return answer(200, { character_count: 1200, character_limit: 500_000 });
      }
      const [text] = (JSON.parse(body) as { text: [string] }).text;
      sent.push(text);
      // One that it does not know fails.
      return NAMES[text] ? answer(200, { translations: [{ text: NAMES[text] }] }) : answer(500, {});
    });
  });
  await new Promise<void>((ready) => deepl.listen(0, "127.0.0.1", ready));
  git = await startGit();
  stop = await startEmpty("english", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
    CRM_TRANSLATION_URL: `http://127.0.0.1:${(deepl.address() as AddressInfo).port}`,
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  deepl.close();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);
const typed = (page: Page, name: string) => page.locator(".pg").getByLabel(name, { exact: true });

test("names are proposed in English once the CRM has a key", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy } = all;
  await claire(copy.id, "POST", "/environments/batch");
  const sales = { key: "sales", labels: { fr: "Ventes" }, descriptions: {}, needs: [] };
  await claire(copy.id, "POST", "/schemas/modules", sales);
  const page = await pageOf(browser, all.token);

  // The key is tried, kept, then never shown.
  await page.goto(`${HOME}/administration`);
  await page.getByRole("link", { name: "Traduction" }).click();
  await expect(page.getByText("Aucune clé", { exact: false })).toBeVisible();
  await page.getByLabel("Clé DeepL").fill("wrong");
  await page.getByRole("button", { name: "Enregistrer la clé" }).click();
  await expect(page.getByText("Le service refuse la clé d'accès.")).toBeVisible();
  await page.getByLabel("Clé DeepL").fill(KEY);
  await page.getByRole("button", { name: "Enregistrer la clé" }).click();
  await expect(page.getByText("La traduction est active.")).toBeVisible();
  await expect(page.getByText(/1\s200 caractères utilisés sur 500\s000/)).toBeVisible();
  await expect(page.getByLabel("Nouvelle clé DeepL")).toHaveValue("");

  // Typed letter by letter, the name is sent once.
  await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
  await page.getByRole("link", { name: "Ajouter un objet", exact: true }).click(SLOW);
  const english = typed(page, "Nom en anglais");
  // The module, shown until the form comes, has a name too.
  await expect(english).toBeVisible();
  await typed(page, "Nom").pressSequentially("Opportunité", { delay: 30 });
  await expect(english).toHaveValue("Opportunity");
  await expect(page.getByText("Traduit automatiquement", { exact: false })).toBeVisible();
  await expect(page.locator(".pg").getByText("opportunity", { exact: true })).toBeVisible();
  expect(sent).toEqual(["Opportunité"]);

  // It follows the name, until someone writes it.
  await typed(page, "Nom").fill("Devis");
  await expect(english).toHaveValue("Quote");
  await english.fill("Estimate");
  await expect(page.getByText("Traduit automatiquement", { exact: false })).toHaveCount(0);
  await typed(page, "Nom").fill("Ventes");
  await page.waitForTimeout(1500);
  await expect(english).toHaveValue("Estimate");
  expect(sent).toEqual(["Opportunité", "Devis"]);

  // When it fails, the name is typed, as before.
  await english.fill("");
  await typed(page, "Nom").fill("Inconnu");
  await expect.poll(() => sent).toContain("Inconnu");
  await expect(english).toHaveValue("");
  await english.fill("Unknown");
  await typed(page, "Au pluriel").fill("Inconnus");
  await page.getByRole("button", { name: "Créer l'objet" }).click();
  await expect(page.getByText("L'objet est créé.")).toBeVisible(SLOW);

  // In the diagram: a field is named in its place, and the rest follows.
  const table = page.getByRole("group", { name: /^Inconnus/ });
  const line = (name: string) => table.getByRole("button", { name, exact: false });
  const plus = table.getByRole("button", { name: "Nouveau champ dans « Inconnus »" });
  const input = table.getByRole("textbox");
  await plus.click();
  await expect(input).toBeFocused();
  // Just above the line that adds one.
  const [above, below] = [await input.boundingBox(), await plus.boundingBox()];
  expect(above!.y).toBeLessThan(below!.y);
  await input.press("Escape");
  await expect(input).toHaveCount(0);
  await expect(plus).toBeFocused();
  await plus.press("Enter");
  await input.fill("Priorité");
  await page.screenshot({ path: "test-results/inline-field.png" });
  await input.press("Enter");
  await expect(line("Priorité")).toBeVisible(SLOW);
  await expect(page.getByText("Le champ « Priorité » est créé.")).toBeVisible();
  await expect(page.locator(".pg").getByText("priority", { exact: true })).toBeVisible();
  await expect(plus).toBeFocused();

  // A name that cannot be translated goes on in the grid, where nothing typed is lost.
  await plus.click();
  await input.fill("Bidule");
  await input.press("Enter");
  await expect(typed(page, "Nom")).toHaveValue("Bidule", SLOW);
  await expect(page.getByText("Ajoutez le nom en anglais", { exact: false })).toBeVisible();
  await english.fill("Gadget");
  await page.getByRole("button", { name: "Créer le champ", exact: true }).click();
  await expect(line("Bidule")).toBeVisible(SLOW);

  // Named again with a double click. The plural of an object follows, and can be corrected.
  await line("Priorité").dblclick();
  await expect(input).toHaveValue("Priorité");
  await input.fill("Urgence");
  await input.press("Enter");
  await expect(line("Urgence")).toBeVisible(SLOW);
  await expect(typed(page, "Nom")).toHaveValue("Urgence");
  await table.getByRole("button", { name: /^Inconnus/ }).dblclick();
  await expect(input).toHaveValue("Inconnu");
  await input.fill("Demande d'aide");
  // Going elsewhere keeps it too.
  await page.locator(".react-flow__pane").click({ position: { x: 20, y: 20 } });
  await expect(page.getByRole("group", { name: /^Demandes d'aide/ })).toBeVisible(SLOW);
  await expect(typed(page, "Au pluriel")).toHaveValue("Demandes d'aide");
  await typed(page, "Nom").fill("Cheval");
  await expect(typed(page, "Au pluriel")).toHaveValue("Chevaux");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  // What the CRM supplies does not change.
  const whole = page.getByRole("group", { name: /^Chevaux/ });
  await whole.getByRole("button", { name: "Date de création" }).dblclick();
  await expect(whole.getByRole("textbox")).toHaveCount(0);

  // A company that works in English: both ways, for each name.
  const culture = { culture: "en-GB", cultures: ["en-GB", "fr-FR"] };
  await claire(copy.id, "PUT", "/tenant/cultures", culture);
  await claire("", "PUT", "/auth/culture", { tenant_id: copy.id, culture: "fr-FR" });
  await page.goto(`${HOME}/${copy.slug}/objets/nos-modules/sales`);
  await page.getByRole("link", { name: "Ajouter un objet", exact: true }).click(SLOW);
  await typed(page, "Nom en anglais").fill("Ticket");
  await typed(page, "Au pluriel").fill("Tickets");
  await expect(typed(page, "Français")).toHaveValue("Billet");
  await expect(typed(page, "Français, au pluriel")).toHaveValue("Billets");
  await typed(page, "Nom en anglais").fill("");
  await typed(page, "Français").fill("Priorité");
  await expect(typed(page, "Nom en anglais")).toHaveValue("Priority");
  await expect(typed(page, "Français")).toHaveValue("Priorité");

  // Taken away: nothing is sent any more.
  await page.goto(`${HOME}/administration/traduction`);
  await page.getByRole("button", { name: "Retirer la clé" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Retirer la clé" }).click();
  await expect(page.getByText("Aucune clé", { exact: false })).toBeVisible();
  await page.close();
});
