import type { Page } from "@playwright/test";
import { expect, giveOneself, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

const PORT = 3102;
const GENERAL = `http://127.0.0.1:${PORT}`;
const at = (name: string) => `http://${name}.localhost:${PORT}`;
let stop: () => void;

// The host is common to the whole CRM: the other tests must not see it change.
test.beforeAll(async () => {
  stop = await startEmpty("addresses", `127.0.0.1:${PORT}`, {
    CRM_PUBLIC_URL: GENERAL,
    CRM_SECRET_KEY: "ab".repeat(32),
  });
});

test.afterAll(() => stop());

async function signIn(page: Page) {
  await page.getByLabel("E-mail").fill("claire@norelia.test");
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
}

async function noOverflow(page: Page) {
  const size = page.viewportSize()!;
  await page.setViewportSize({ width: 390, height: 844 });
  const { scroll, width } = await page.evaluate(() => ({
    scroll: document.documentElement.scrollWidth,
    width: window.innerWidth,
  }));
  expect(scroll).toBeLessThanOrEqual(width);
  await page.setViewportSize(size);
}

test("an address of its own for each company", async ({ page, browser }) => {
  // Nothing waits for long here, but there are some two hundred steps.
  test.slow();
  await page.goto(GENERAL);
  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByLabel("E-mail").fill("claire@norelia.test");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await giveOneself(page);
  await page.getByLabel("Nom de l'entreprise").fill("Norélia");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page).toHaveURL(`${GENERAL}/norelia/reglages`);

  // Without host: the name changes, not the address, then the address.
  await page.getByRole("link", { name: "Réglages" }).click();
  await expect(page.getByText("Aucun host n'est réglé pour l'instant.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Tester" })).toBeDisabled();
  await page.getByLabel("Nom", { exact: true }).fill("Norélia Groupe");
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page.getByText("Réglages enregistrés.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Norélia Groupe, changer d'entreprise" })).toBeVisible();
  await page.getByLabel("Adresse dans le CRM").fill("admin");
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page.getByText("Cette adresse est réservée.")).toBeVisible();
  await expect(page.getByLabel("Adresse dans le CRM")).toHaveValue("admin");
  await page.getByRole("button", { name: "Annuler" }).first().click();
  await expect(page.getByLabel("Adresse dans le CRM")).toHaveValue("norelia");
  await page.getByLabel("Adresse dans le CRM").fill("norelia-groupe");
  await expect(page.getByText(`L'ancienne adresse, 127.0.0.1:${PORT}/norelia,`)).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page).toHaveURL(`${GENERAL}/norelia-groupe/reglages`);
  await page.goto(`${GENERAL}/norelia/objets/contact`);
  await expect(page).toHaveURL(`${GENERAL}/norelia-groupe/objets/contact`);
  await expect(page.getByRole("heading", { name: "Modules", exact: true })).toBeVisible();

  // The host, from the screen of the global administrator.
  await page.getByRole("link", { name: "Norélia Groupe, changer d'entreprise" }).click();
  await page.getByRole("link", { name: "Administrer le CRM" }).click();
  await expect(page.getByRole("heading", { name: "Adresse du site" })).toBeVisible();
  // Kept even though it is not ready, and companies stay where they are.
  await page.getByLabel("Host").fill(" T.Example.com ");
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page.getByText("Réglages enregistrés.")).toBeVisible();
  await expect(page.getByLabel("Host")).toHaveValue("t.example.com");
  const waiting = page.getByRole("status").filter({ hasText: "En attente." });
  await expect(waiting).toContainText("CRM_PUBLIC_URL");
  await noOverflow(page);
  await page.reload();
  await expect(waiting).toBeVisible();
  await expect(page.getByLabel("Host")).toHaveValue("t.example.com");
  await page.getByRole("link", { name: "Mes entreprises" }).click();
  await page.getByRole("link", { name: "Norélia Groupe" }).click();
  await expect(page).toHaveURL(`${GENERAL}/norelia-groupe/comptes`);
  // The address to come can be tested before it is used.
  await page.getByRole("link", { name: "Réglages" }).click();
  await expect(page.getByLabel("Adresse web")).toHaveValue(
    `http://norelia-groupe.t.example.com:${PORT}`,
  );
  await expect(page.getByText("Pas encore utilisée")).toBeVisible();
  await page.getByRole("button", { name: "Tester" }).click();
  await expect(page.getByText("L'adresse du CRM (CRM_PUBLIC_URL) doit être en https.")).toBeVisible();
  await noOverflow(page);
  await page.goto(`${GENERAL}/administration`);
  await page.getByLabel("Host").fill("localhost");
  const taken = page.getByRole("group", { name: "Noms déjà utilisés par d'autres sites" });
  for (const name of ["Doc", "roles", "doc"]) {
    await taken.getByLabel("Nom à ajouter").fill(name);
    await taken.getByLabel("Nom à ajouter").press("Enter");
  }
  await expect(taken.getByRole("listitem")).toHaveCount(2);
  await taken.getByRole("button", { name: "Retirer roles" }).click();
  // Refused, without losing the list. A name typed but not added counts.
  await taken.getByLabel("Nom à ajouter").fill("a_b");
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(taken.locator(".error")).toContainText("a_b");
  await taken.getByRole("button", { name: "Retirer a_b" }).click();
  await expect(taken.locator(".error")).toHaveCount(0);
  await taken.getByLabel("Nom à ajouter").fill("wiki");
  await taken.getByRole("button", { name: "Ajouter" }).click();
  await expect(taken.getByRole("listitem")).toHaveText([/^doc/, /^wiki/]);
  await noOverflow(page);
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page.getByText("Réglages enregistrés.")).toBeVisible();
  await expect(page.getByText("Actif : ce host est utilisé.")).toBeVisible();

  // The person stays signed in from one address to the other.
  await page.getByRole("link", { name: "Mes entreprises" }).click();
  await page.getByRole("link", { name: "Norélia Groupe" }).click();
  await expect(page).toHaveURL(`${at("norelia-groupe")}/comptes`);
  await expect(page.getByText("Votre premier client vous attend")).toBeVisible();
  await page.getByRole("link", { name: "Réglages" }).click();
  await expect(page).toHaveURL(`${at("norelia-groupe")}/reglages`);
  await expect(page.getByText(`.localhost`, { exact: true })).toBeVisible();
  await expect(page.getByLabel("Adresse web")).toHaveValue(at("norelia-groupe"));
  await page.getByRole("button", { name: "Tester" }).click();
  await expect(page.getByText("Cette adresse mène bien à ce CRM.")).toBeVisible();
  await noOverflow(page);

  // Links made before lead to the same page.
  for (const former of [`${GENERAL}/norelia/reglages`, `${at("norelia")}/reglages`]) {
    await page.goto(former);
    await expect(page).toHaveURL(`${at("norelia-groupe")}/reglages`);
    await expect(page.getByLabel("Nom", { exact: true })).toHaveValue("Norélia Groupe");
  }

  // Changing the address from the address itself.
  await page.getByLabel("Adresse dans le CRM").fill("norelia-france");
  await page.getByRole("button", { name: "Enregistrer" }).first().click();
  await expect(page).toHaveURL(`${at("norelia-france")}/reglages`);
  await expect(page.getByLabel("Adresse dans le CRM")).toHaveValue("norelia-france");

  // Another company, and a page that does not exist.
  await page.getByRole("link", { name: "Norélia Groupe, changer d'entreprise" }).click();
  await expect(page).toHaveURL(`${GENERAL}/?choix`);
  await page.getByRole("button", { name: "Créer une entreprise" }).click();
  await page.getByLabel("Nom de l'entreprise").fill("Doc");
  await page.getByRole("button", { name: "Créer l'entreprise" }).click();
  await expect(page).toHaveURL(`${at("doc-2")}/reglages`);
  await page.goto(`${at("doc-2")}/nulle-part`);
  await expect(page.getByRole("heading", { name: "Cette page n'existe pas" })).toBeVisible();

  // A stranger signs in at the address of the company, and stays there.
  const context = await browser.newContext();
  const other = await context.newPage();
  await other.goto(`${at("norelia-france")}/objets/contact`);
  await expect(other.getByRole("heading", { name: "Norélia Groupe" })).toBeVisible();
  await signIn(other);
  await expect(other.getByRole("heading", { name: "Modules", exact: true })).toBeVisible();
  // Signed in only there: the general address learns it on the way.
  await other.getByRole("link", { name: "Norélia Groupe, changer d'entreprise" }).click();
  await expect(other.getByRole("heading", { name: "Mes entreprises" })).toBeVisible();
  // Someone else's code, or a link to another site of the host, opens nothing.
  await other.goto(`${at("doc-2")}/relais#rel_unknown`);
  await expect(other.getByRole("heading", { name: "Doc" })).toBeVisible();
  await other.goto(`${GENERAL}/relais?vers=doc&defi=${"0".repeat(64)}`);
  await expect(other).toHaveURL(`${GENERAL}/`);
  await context.close();

  // A provider sends people back to the general address, which passes them on.
  await page.goto(`${at("norelia-france")}/comptes`);
  await page.evaluate(() => {
    const pending = { flowToken: "flw_1", state: "state-1", from: "/objets/contact" };
    sessionStorage.setItem("crm.oidc", JSON.stringify(pending));
  });
  const origin = at("norelia-france");
  await page.route("**/api/auth/oidc/return", (route) => route.fulfill({ json: { origin } }));
  await page.route("**/api/auth/oidc/finish", (route) => {
    expect(route.request().postDataJSON()).toEqual({
      provider_id: "provider-1",
      state: "state-1",
      code: "code-1",
      flow_token: "flw_1",
    });
    return route.fulfill({ json: { linked: true } });
  });
  await page.goto(`${GENERAL}/connexion/provider-1?state=state-1&code=code-1`);
  await expect(page).toHaveURL(`${origin}/objets/contact`);
  await expect(page.getByRole("heading", { name: "Modules", exact: true })).toBeVisible();

  // Signing out counts for all the addresses.
  await page.goto(`${at("norelia-france")}/comptes`);
  const closed = page.waitForResponse("**/api/auth/logout");
  await page.getByRole("button", { name: "Se déconnecter" }).click();
  await expect(page.getByLabel("E-mail")).toBeVisible();
  await closed;
  await page.goto(`${GENERAL}/administration`);
  await expect(page.getByLabel("Mot de passe", { exact: true })).toBeVisible();
  await signIn(page);
  await expect(page.getByRole("heading", { name: "Adresse du site" })).toBeVisible();

  // While a host is being checked, its spinner stays small, beside the text.
  const settings = "**/api/auth/site/settings";
  await page.route(settings, (route) =>
    route.fulfill({
      json: {
        host: null,
        waiting_host: "crm.test",
        obstacle: "checking",
        reserved_names: [],
        validate_emails: false,
      },
    }),
  );
  await page.reload();
  await expect(page.getByText("Vérification des adresses en .crm.test…")).toBeVisible();
  const size = await page
    .locator(".banner .spinner")
    .evaluate(({ offsetWidth, offsetHeight }: HTMLElement) => [offsetWidth, offsetHeight]);
  expect(size).toEqual([22, 22]);
  await page.unroute(settings);

  // The countries, common to all companies too.
  await page.getByRole("link", { name: "Pays" }).click();
  await expect(page).toHaveURL(`${GENERAL}/administration/pays`);
  await expect(page.getByText("250 pays")).toBeVisible();
  await noOverflow(page);
  await page.getByRole("searchbox").fill("4108");
  await expect(page.getByText("1 pays")).toBeVisible();
  const swiss = page.getByRole("row", { name: /^Suisse CH CHE/ });
  await swiss.getByText(/cultures$/).click();
  await expect(swiss.getByRole("row", { name: "fr-CH français 4108" })).toBeVisible();
  await noOverflow(page);

  // By currency, its name or its code. The main one is first.
  const search = page.getByRole("searchbox");
  for (const euro of ["euro", "EUR"]) {
    await search.fill(euro);
    for (const country of ["France FR FRA", "Croatie HR HRV", "Bulgarie BG BGR"]) {
      await expect(
        page.getByRole("row", { name: new RegExp(`^${country} euro EUR `) }),
      ).toBeVisible();
    }
    await expect(page.getByRole("row", { name: /^Suisse/ })).toHaveCount(0);
  }
  await search.fill("Panama");
  await expect(
    page.getByRole("row", {
      name: /^Panama PA PAN balboa panaméen PAB dollar des États-Unis USD/,
    }),
  ).toBeVisible();
  // Before all those that use its dollar.
  await search.fill("États-Unis");
  await expect(page.locator("tbody > tr").first()).toContainText("USA");

  await search.fill("Antarctique");
  await expect(
    page.getByRole("row", { name: "Antarctique AQ ATA Aucune Aucune Non connus" }),
  ).toBeVisible();

  await search.fill("Atlantide");
  await expect(page.getByText("Aucun pays ne correspond.")).toBeVisible();
});
