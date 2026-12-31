import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3108";
let stop: () => void;

test.beforeAll(async () => {
  stop = await startEmpty("customer_admins", ADDRESS);
});

test.afterAll(() => stop());

interface Session {
  token: string;
  customers: { id: string }[];
}

async function call<T>(token: string, method: string, path: string, data: unknown = undefined) {
  const response = await fetch(`http://${ADDRESS}/api${path}`, {
    method,
    headers: {
      "content-type": "application/json",
      ...(token && { authorization: `Bearer ${token}` }),
    },
    ...(data === undefined ? {} : { body: JSON.stringify(data) }),
  });
  expect(response.ok, `${method} ${path}`).toBe(true);
  return (await response.json()) as T;
}

/** Signs up, then creates a customer account. */
async function customerOf(name: string, email: string, customer: string) {
  const account = { name, email, password: PASSWORD };
  const { token } = await call<Session>("", "POST", "/auth/sign-up", account);
  const { customers } = await call<Session>(token, "POST", "/auth/customers", { name: customer });
  return { token, id: customers[0]!.id };
}

async function invite(page: Page, email: string) {
  await page.getByRole("button", { name: "Inviter une personne" }).click();
  await page.getByLabel("E-mail").fill(email);
  await page.getByRole("button", { name: "Créer le lien" }).click();
  await expect(page.getByRole("heading", { name: `Envoyez ce lien à ${email}` })).toBeVisible();
  return page.getByLabel("Lien d'invitation").inputValue();
}

test("several people administer a customer account", async ({ page, browser }) => {
  const administrator = { name: "Gaëlle Bertin", email: "gaelle@crm.test", password: PASSWORD };
  const gaelle = await call<Session>("", "POST", "/auth/setup", administrator);
  const claire = await customerOf("Claire Morvan", "claire@norelia.test", "Groupe Norélia");
  const bruno = await customerOf("Bruno Caron", "bruno@caron.test", "Caron et fils");
  const [main] = await call<{ id: string }[]>(gaelle.token, "GET", "/auth/servers");
  await call(gaelle.token, "PUT", `/auth/customers/${claire.id}/resources`, {
    server_id: main!.id,
    limits: { tenants: 3, space_gb: 50 },
  });
  await call(claire.token, "POST", "/auth/tenants", { name: "Norélia", customer_id: claire.id });

  await page.addInitScript((token) => localStorage.setItem("crm.session", token), claire.token);
  await page.goto(`http://${ADDRESS}/?choix`);
  await page.getByRole("link", { name: "Administrateurs" }).click();
  await expect(page.getByRole("heading", { name: "Administrateurs" })).toBeVisible();
  await expect(page.getByText("Personne d'autre n'administre ce compte client.")).toBeVisible();

  // Cancelled: the link no longer lets anyone in.
  const lost = await invite(page, "paul@norelia.test");
  await page
    .getByRole("button", { name: "Annuler l'invitation de paul@norelia.test" })
    .click();
  await expect(page.getByText("Invitation en attente")).toHaveCount(0);
  await expect(page.getByLabel("Lien d'invitation")).toHaveCount(0);

  const link = await invite(page, "paul@norelia.test");
  await expect(page.getByText(/Invitation en attente, valable jusqu'au \d/)).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.getByRole("button", { name: "Copier le lien" }).click();
  await expect(page.getByText("Lien copié.")).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(link);
  await page.getByRole("button", { name: "Fermer" }).click();
  await page.getByRole("button", { name: "Inviter une personne" }).click();
  await page.getByLabel("E-mail").fill("paul@norelia.test");
  await page.getByRole("button", { name: "Créer le lien" }).click();
  await expect(page.getByText("Une invitation attend déjà cette personne.")).toBeVisible();
  await page.getByRole("button", { name: "Annuler", exact: true }).click();

  const paul = await (await browser.newContext({ locale: "fr-FR" })).newPage();
  await paul.goto(lost);
  await expect(paul.getByText("Cette invitation n'est plus valable.")).toBeVisible();
  await paul.goto("about:blank");
  await paul.goto(link);
  await expect(paul.getByRole("heading", { name: "Administrer Groupe Norélia" })).toBeVisible();
  await expect(paul.getByText("Claire Morvan vous invite à administrer")).toBeVisible();
  await paul.getByLabel("Votre nom").fill("Paul Renaud");
  await paul.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await paul.getByRole("button", { name: "Créer mon accès" }).click();

  // The company is there, but only opens once asked for.
  await expect(paul.getByRole("heading", { name: "Mes entreprises" })).toBeVisible();
  await expect(paul.getByText("Vous n'y avez pas accès")).toBeVisible();
  await expect(paul.getByText(/^\d+\sMo$/)).toBeVisible();
  await paul.getByRole("button", { name: "Me donner accès à Norélia" }).click();
  await paul.getByRole("link", { name: /Norélia.*Administrateur/ }).click();
  await expect(paul.getByRole("link", { name: "Norélia, changer d'entreprise" })).toBeVisible();

  // Someone who has their own customer account goes from one to the other.
  await page.reload();
  const other = await invite(page, "bruno@caron.test");
  const third = await (await browser.newContext({ locale: "fr-FR" })).newPage();
  await third.goto(other);
  await third.getByLabel("Votre mot de passe").fill("not the right one");
  await third.getByRole("button", { name: "Accepter l'invitation" }).click();
  await expect(third.getByText("Mot de passe incorrect.")).toBeVisible();
  await third.getByLabel("Votre mot de passe").fill(PASSWORD);
  await third.getByRole("button", { name: "Accepter l'invitation" }).click();
  await expect(third).toHaveURL(`http://${ADDRESS}/compte/${claire.id}`);
  await third.getByLabel("Groupe Norélia, changer de compte client").click();
  await third.getByRole("link", { name: "Caron et fils" }).click();
  await expect(third).toHaveURL(`http://${ADDRESS}/compte/${bruno.id}`);
  await expect(third.getByText("En préparation")).toBeVisible();
  await expect(third.getByText("Vous n'y avez pas accès")).toHaveCount(0);

  await page.reload();
  await page.getByRole("button", { name: "Retirer Paul Renaud" }).click();
  await expect(page.getByText("Ses accès aux entreprises ne changent pas.")).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Retirer" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByText("Paul Renaud")).toHaveCount(0);
  await paul.goto(`http://${ADDRESS}/compte/${claire.id}/administrateurs`);
  await expect(paul.getByRole("heading", { name: "Bonjour Paul" })).toBeVisible();
  await expect(paul.getByRole("link", { name: /Norélia/ })).toBeVisible();
});
