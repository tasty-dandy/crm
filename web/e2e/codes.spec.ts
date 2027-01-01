import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { phoneCode } from "./phone.ts";
import { startProvider } from "./provider.ts";
import { startEmpty } from "./server.ts";

// A CRM of its own: providers need to know its address.
const ADDRESS = "127.0.0.1:3191";
const SITE = `http://${ADDRESS}`;
const CLAIRE = "claire@norelia.fr";
const PAUL = "paul@norelia.fr";
let stop: () => Promise<void>;
let provider: Awaited<ReturnType<typeof startProvider>>;

test.beforeAll(async () => {
  provider = await startProvider();
  stop = await startEmpty("codes", ADDRESS, {
    CRM_PUBLIC_URL: SITE,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(async () => {
  provider.stop();
  await stop();
});

/** A company with Claire, who administers everything, and Paul. */
async function company() {
  let token = "";
  let tenant = "";
  const call = async (method: string, path: string, data?: unknown) => {
    const response = await fetch(`${SITE}/api${path}`, {
      method,
      headers: {
        "content-type": "application/json",
        ...(token && { authorization: `Bearer ${token}` }),
        ...(tenant && { "x-tenant": tenant }),
      },
      ...(data !== undefined && { body: JSON.stringify(data) }),
    });
    expect(response.ok, `${method} ${path} ${response.ok || (await response.clone().text())}`).toBe(true);
    return response.json();
  };
  const claire = { name: "Claire Morvan", email: CLAIRE, password: PASSWORD };
  ({ token } = await call("POST", "/auth/setup", claire));
  const made = await call("POST", "/auth/customers", { name: "Norélia" });
  const customer_id = made.customers[0].id;
  const [{ id: server_id }] = await call("GET", "/auth/servers");
  const resources = { server_id, max_tenants: 3, max_bytes: 10 * 1024 ** 3 };
  await call("PUT", `/auth/customers/${customer_id}/resources`, resources);
  const norelia = { customer_id, name: "Norélia", slug: null, culture: "fr-FR" };
  await call("POST", "/auth/tenants", norelia);
  const ready = async () => {
    const { tenants } = await call("GET", "/auth/me");
    tenant = tenants[0]?.id ?? "";
    return tenant;
  };
  await expect.poll(ready, { timeout: 20_000 }).not.toBe("");
  const profiles: { id: string; builtin: string | null }[] = await call("GET", "/profiles");
  const profile_id = profiles.find(({ builtin }) => builtin === "default")!.id;
  const invitation = await call("POST", "/users/invitations", { email: PAUL, profile_id });
  const paul = { token: invitation.token, password: PASSWORD, name: "Paul Renaud" };
  await call("POST", "/auth/invitation", paul);
}

async function signIn(page: Page, email: string) {
  await page.getByLabel("E-mail").fill(email);
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
}

/** Gives the key to the phone. Returns it with the backup codes. */
async function createCode(page: Page) {
  await expect(page.getByRole("img", { name: "Image à scanner" })).toBeVisible();
  const key = await page.locator(".to-copy").innerText();
  await page.getByLabel("3. Le code affiché par l'application").fill(phoneCode(key));
  await page.getByRole("button", { name: "Activer", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Gardez vos codes de secours" })).toBeVisible();
  const codes = await page.locator(".backup-codes li").allInnerTexts();
  expect(codes).toHaveLength(8);
  await page.getByRole("button", { name: "Je les ai gardés" }).click();
  return { key, codes };
}

test("a company is entered with a code, then only with its provider", async ({ page, browser }) => {
  test.setTimeout(120_000);
  await company();
  await page.goto(`${SITE}/norelia/reglages/connexion`);
  await signIn(page, CLAIRE);

  // Claire requires a code: she is the first one asked for it.
  await page.getByRole("checkbox", { name: "Exiger un code en plus du mot de passe" }).click();
  const asking = page.getByRole("dialog", { name: "Exiger un code" });
  await expect(asking.getByText("2 membres sur 2 n'ont pas encore de code.")).toBeVisible();
  await asking.getByRole("button", { name: "Activer" }).click();
  await expect(page.getByText("Norélia exige un code en plus du mot de passe.")).toBeVisible();
  const { codes } = await createCode(page);
  await expect(page.getByRole("checkbox", { name: "Exiger un code en plus du mot de passe" })).toBeChecked();

  // From now on it is asked after the password. A backup code replaces the phone, once.
  await page.getByRole("button", { name: "Se déconnecter" }).click();
  await signIn(page, CLAIRE);
  await expect(page.getByLabel("Code de votre application")).toBeFocused();
  await page.getByLabel("Code de votre application").fill("000000");
  await page.getByRole("button", { name: "Entrer", exact: true }).click();
  await expect(page.getByText("Il change toutes les 30 secondes")).toBeVisible();
  await page.getByRole("button", { name: "J'ai perdu mon téléphone" }).click();
  await expect(page.getByText("Contactez l'administrateur du CRM.")).toBeVisible();
  await expect(page.getByText("Ce code n'est pas bon")).toBeHidden();
  await page.getByLabel("Un de vos codes de secours").fill(codes[0]!);
  await page.getByRole("button", { name: "Entrer", exact: true }).click();
  await expect(page.getByText("Vous êtes entré. Il reste 7 codes de secours.")).toBeVisible();
  await page.getByRole("button", { name: "Fermer" }).click();
  await expect(page.getByText("Vous êtes entré.")).toBeHidden();

  // The provider is tried, then offered. Claire has to have entered with it to impose it.
  await page.getByRole("link", { name: "Ajouter un service" }).click();
  await page.getByRole("radio", { name: "Un autre" }).check();
  await page.getByLabel("Nom sur le bouton").fill("Norélia ID");
  await page.getByLabel("Adresse du service").fill(provider.state.issuer);
  await page.getByLabel("Identifiant client").fill("crm");
  await page.getByLabel("Secret client", { exact: true }).fill("le bon secret");
  await page.getByRole("button", { name: "Enregistrer et tester" }).click();
  await page.getByRole("button", { name: "Le proposer à tous" }).click();
  const impose = page.getByRole("checkbox", { name: "N'entrer qu'avec Norélia ID" });
  await impose.click();
  const early = page.getByRole("dialog", { name: "Pas encore possible" });
  await expect(early.getByText("vous pourriez vous enfermer dehors")).toBeVisible();
  await early.getByRole("button", { name: "Fermer" }).click();

  const elsewhere = await (await browser.newContext({ locale: "fr-FR" })).newPage();
  await elsewhere.goto(`${SITE}/norelia`);
  await elsewhere.getByRole("button", { name: "Continuer avec Norélia ID" }).click();
  // The page that is left asks for a password too.
  await expect(elsewhere.getByRole("heading", { name: "Première connexion avec Norélia ID" })).toBeVisible();
  await elsewhere.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await elsewhere.getByRole("button", { name: "Relier et entrer" }).click();
  await elsewhere.getByRole("button", { name: "J'ai perdu mon téléphone" }).click();
  await elsewhere.getByLabel("Un de vos codes de secours").fill(codes[1]!);
  await elsewhere.getByRole("button", { name: "Entrer", exact: true }).click();
  await expect(elsewhere.getByText("Il reste 6 codes de secours.")).toBeVisible();

  await page.reload();
  await impose.click();
  const imposing = page.getByRole("dialog", { name: "N'entrer qu'avec Norélia ID" });
  await expect(imposing.getByText("1 membre n'est jamais entré")).toContainText("Paul Renaud");
  await imposing.getByRole("button", { name: "Activer" }).click();
  await expect(impose).toBeChecked();
  await expect(page.getByText("Si Norélia ID est en panne")).toBeVisible();
  await expect(page.getByText("Pour les administrateurs, en secours")).toBeVisible();

  // Paul only has his password: he learns what to enter with.
  const paul = await (await browser.newContext({ locale: "fr-FR" })).newPage();
  await paul.goto(`${SITE}/norelia`);
  await expect(paul.getByRole("button", { name: "Continuer avec Norélia ID" })).toBeVisible();
  await expect(paul.getByLabel("Mot de passe", { exact: true })).toHaveCount(0);
  await paul.getByRole("button", { name: "Norélia ID ne marche pas ?" }).click();
  await expect(paul.getByText("Réservé aux administrateurs")).toBeVisible();
  await signIn(paul, PAUL);
  await expect(paul.getByText("On n'entre dans Norélia qu'avec Norélia ID.")).toBeVisible();
  await expect(paul.getByRole("button", { name: "Continuer avec Norélia ID" })).toBeVisible();

  // He creates a code, then loses his phone.
  await paul.getByRole("link", { name: "Ma connexion" }).click();
  await paul.getByRole("button", { name: "Activer le code" }).click();
  await createCode(paul);
  await expect(paul.getByText("Votre code est actif")).toBeVisible();
  await expect(paul.getByText("Il reste 8 codes de secours.")).toBeVisible();
  await page.goto(`${SITE}/administration/codes-perdus`);
  await page.getByLabel("E-mail de la personne").fill(PAUL);
  await page.getByRole("button", { name: "Retirer son code" }).click();
  const removing = page.getByRole("dialog", { name: `Retirer le code de ${PAUL} ?` });
  await removing.getByRole("button", { name: "Retirer son code" }).click();
  await expect(page.getByText("Le code de Paul Renaud est retiré.")).toBeVisible();
  await paul.reload();
  await expect(paul.getByRole("button", { name: "Se connecter" })).toBeVisible();
});
