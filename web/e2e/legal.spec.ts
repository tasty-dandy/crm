import type { Page } from "@playwright/test";
import { expect, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

/** The terms of use and the legal notice: written, published, accepted, then accepted again. */

const ADDRESS = "127.0.0.1:3173";
const SITE = `http://${ADDRESS}`;
const ACCEPT = "J'accepte les conditions générales d'utilisation";
const PUBLISHER = {
  "Nom de la société": "Yoops",
  Adresse: "1 rue du Port, 44000 Nantes",
  "Numéro d'immatriculation": "RCS Nantes 123 456 789",
  "Responsable de la publication": "Gaëlle Bertin",
  "E-mail de contact": "contact@yoops.test",
  "Adresse et téléphone de l'hébergeur": "2 rue Kellermann, 59100 Roubaix, 09 72 10 10 07",
  "Pays où sont les données": "France",
  "Droit et tribunaux": "Droit français, tribunaux de Nantes",
};
let stop: () => void;

// The second one goes on with the CRM of the first.
test.describe.configure({ mode: "serial" });

test.beforeAll(async () => {
  stop = await startEmpty("legal", ADDRESS);
});

test.afterAll(() => stop());

/** In the folder of this variable, to look at them. */
async function shot(page: Page, name: string) {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/legal-${name}.png`, fullPage: true });
}

async function onPhone(page: Page, name: string) {
  const size = page.viewportSize()!;
  await page.setViewportSize({ width: 390, height: 844 });
  const wide = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(wide, name).toBeLessThanOrEqual(390);
  await shot(page, `${name}-phone`);
  await page.setViewportSize(size);
}

async function call<T>(token: string, method: string, path: string, body?: unknown): Promise<T> {
  const answer = await fetch(`${SITE}/api${path}`, {
    method,
    headers: { authorization: `Bearer ${token}`, "content-type": "application/json" },
    ...(body !== undefined && { body: JSON.stringify(body) }),
  });
  expect(answer.ok, `${method} ${path}`).toBe(true);
  return (await answer.json()) as T;
}

const tokenOf = (page: Page) => page.evaluate(() => localStorage.getItem("crm.session")!);

async function publishAgain(gaelle: Page, text: string, asks: boolean, version: number) {
  await gaelle.goto(`${SITE}/administration/textes-legaux/conditions/fr`);
  await gaelle.getByLabel("Texte", { exact: true }).fill(text);
  // Saves the draft first.
  await gaelle.getByRole("button", { name: "Publier…" }).click();
  const dialog = gaelle.getByRole("dialog", { name: `Publier la version ${version} ?` });
  await expect(dialog.getByText(`La version ${version - 1} reste consultable.`)).toBeVisible();
  const box = dialog.getByLabel("Demander à chacun de l'accepter");
  await expect(box).not.toBeChecked();
  if (asks) await box.check();
  if (asks) await shot(gaelle, "publish");
  await dialog.getByRole("button", { name: "Publier", exact: true }).click();
  await expect(dialog).toBeHidden();
}

test("terms of use, from the draft to the people who accept them", async ({ page, browser }) => {
  test.setTimeout(120_000);
  // Nothing is published: nothing appears.
  await page.goto(SITE);
  await page.getByLabel("Votre nom").fill("Gaëlle Bertin");
  await page.getByLabel("E-mail").fill("gaelle@yoops.test");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await expect(page.getByRole("checkbox")).toHaveCount(0);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await page.getByRole("link", { name: "Administrer le CRM" }).click();

  // Someone who will have an account from before.
  const other = await browser.newContext({ locale: "fr-FR" });
  const claire = await other.newPage();
  await claire.goto(`${SITE}/inscription`);
  await claire.getByLabel("Votre nom").fill("Claire Morvan");
  await expect(claire.getByRole("checkbox")).toHaveCount(0);
  await expect(claire.getByRole("link", { name: "Mentions légales" })).toHaveCount(0);
  await claire.getByLabel("E-mail").fill("claire@norelia.test");
  await claire.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await claire.getByRole("button", { name: "Créer mon accès" }).click();
  await claire.getByLabel("Nom du compte client").fill("Groupe Norélia");

  // Writing.
  await page.getByRole("link", { name: "Textes légaux" }).click();
  await expect(page.getByText("Pas encore publiées")).toHaveCount(2);
  await expect(page.getByText("9 à remplir")).toBeVisible();
  await page.getByRole("link", { name: "Informations de l'éditeur" }).click();
  for (const [label, value] of Object.entries(PUBLISHER)) {
    await page.getByLabel(label, { exact: true }).fill(value);
  }
  await shot(page, "publisher");
  await onPhone(page, "publisher");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByRole("button", { name: "Enregistré", exact: true })).toBeVisible();
  await page.getByRole("main").getByRole("link", { name: "Textes légaux" }).click();
  await expect(page.getByText("1 à remplir")).toBeVisible();

  await page.getByRole("link", { name: "Conditions générales d'utilisation" }).click();
  const text = page.getByLabel("Texte", { exact: true });
  await expect(text).toHaveValue(/édité par \{Société\} \(« nous »\)/);
  const preview = page.getByRole("region", { name: "Aperçu du brouillon" });
  await expect(preview.getByText("édité par Yoops")).toBeVisible();
  await expect(preview.getByText("Hébergeur : à remplir")).toBeVisible();
  await shot(page, "draft");
  await onPhone(page, "draft");
  await page.getByRole("button", { name: "Publier…" }).click();
  await expect(page.getByRole("alert")).toContainText("Il manque dans ce texte : Hébergeur.");
  await shot(page, "refused");
  await preview.getByRole("link", { name: "La remplir" }).click();
  await page.getByLabel("Hébergeur", { exact: true }).fill("OVHcloud");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByRole("button", { name: "Enregistré", exact: true })).toBeVisible();

  // Other languages show the French text, until one is written.
  await page.goto(`${SITE}/administration/textes-legaux/conditions/en`);
  await expect(page.getByText("Pas de texte en anglais")).toBeVisible();
  await text.fill("# Terms\nBy ");
  await text.press("End");
  await page.getByRole("button", { name: "Société", exact: true }).click();
  await expect(text).toHaveValue("# Terms\nBy {Société}");
  await expect(preview.getByText("By Yoops")).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer le brouillon" }).click();
  await expect(page.getByText("Pas de texte en anglais")).toBeHidden();
  await page.getByRole("link", { name: "français" }).click();

  // The draft goes back to the text of the CRM.
  await expect(text).toHaveValue(/^# 1\. Objet/);
  await text.fill("À moi");
  await page.getByRole("button", { name: "Enregistrer le brouillon" }).click();
  await page.getByRole("button", { name: "Revenir au texte du CRM" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Revenir au texte du CRM" }).click();
  await expect(text).toHaveValue(/^# 1\. Objet/);

  await page.getByRole("button", { name: "Publier…" }).click();
  const dialog = page.getByRole("dialog", { name: "Publier la version 1 ?" });
  await expect(dialog.getByText("Chacun devra l'accepter")).toBeVisible();
  await expect(dialog.getByRole("checkbox")).toHaveCount(0);
  await dialog.getByRole("button", { name: "Publier", exact: true }).click();
  await expect(dialog).toBeHidden();
  await page.goto(`${SITE}/administration/textes-legaux/mentions/fr`);
  await page.getByRole("button", { name: "Publier…" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Publier", exact: true }).click();
  await expect(page.getByRole("dialog")).toBeHidden();

  // Who administers the CRM accepts like the others, and can still correct the texts.
  await page.getByRole("link", { name: "E-mails" }).click();
  await expect(page.getByRole("heading", { name: "Les conditions d'utilisation" })).toBeVisible();
  await shot(page, "first");
  await page.getByRole("link", { name: "Modifier les textes légaux" }).click();
  await expect(page.getByText(/^Version 1, publiée le/)).toHaveCount(2);
  await shot(page, "list");
  await onPhone(page, "list");
  await page.goto(`${SITE}/administration`);
  await page.getByRole("button", { name: "Accepter et continuer" }).click();
  await expect(page.getByRole("heading", { name: "Adresse du site" })).toBeVisible();

  // Someone at work meanwhile: what was typed stays underneath.
  await claire.getByRole("button", { name: "Créer le compte client" }).click();
  const asked = claire.getByRole("dialog", { name: "Les conditions d'utilisation" });
  await expect(asked).toBeVisible();
  await claire.keyboard.press("Escape");
  await claire.keyboard.press("Escape");
  await expect(asked).toBeVisible();
  await shot(claire, "working");
  await asked.getByRole("button", { name: "Accepter et continuer" }).click();
  await expect(asked).toBeHidden();
  await expect(claire.getByLabel("Nom du compte client")).toHaveValue("Groupe Norélia");
  await claire.getByRole("button", { name: "Créer le compte client" }).click();
  await expect(claire.getByRole("heading", { name: "Groupe Norélia" })).toBeVisible();

  // Signing up, with the box.
  const third = await browser.newContext({ locale: "fr-FR" });
  const paul = await third.newPage();
  await paul.goto(`${SITE}/inscription`);
  const box = paul.getByLabel(ACCEPT);
  await expect(box).not.toBeChecked();
  await paul.getByLabel("Votre nom").fill("Paul Aubry");
  await paul.getByLabel("E-mail").fill("paul@norelia.test");
  await paul.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await shot(paul, "sign-up");
  await onPhone(paul, "sign-up");
  await paul.getByRole("button", { name: "Créer mon accès" }).click();
  await expect(paul.getByRole("alert")).toContainText("Acceptez les conditions");
  await shot(paul, "sign-up-refused");
  await box.check();
  // Another version comes before he goes on.
  await publishAgain(page, "# Objet\nPar {Société}, version courte.", false, 2);
  await paul.getByRole("button", { name: "Créer mon accès" }).click();
  await expect(paul.getByRole("alert")).toContainText("Les conditions viennent de changer.");
  await expect(box).not.toBeChecked();
  const reading = paul.waitForEvent("popup");
  await paul.getByRole("link", { name: "conditions générales d'utilisation" }).click();
  const read = await reading;
  await expect(read.getByText("Par Yoops, version courte.")).toBeVisible();
  await read.getByRole("link", { name: /^Version 1,/ }).click();
  await expect(read.getByText("Cette version n'est plus la dernière.")).toBeVisible();
  await expect(read.getByRole("heading", { name: "1. Objet" })).toBeVisible();
  await shot(read, "text");
  await onPhone(read, "text");
  await read.close();
  await box.check();
  await paul.getByRole("button", { name: "Créer mon accès" }).click();
  await expect(paul.getByRole("heading", { name: /^Bonjour Paul/ })).toBeVisible();

  // That correction asked nobody. Another version does, at the next opening.
  await claire.reload();
  await expect(claire.getByRole("heading", { name: "Groupe Norélia" })).toBeVisible();
  await publishAgain(page, "# Objet\nDe nouveaux engagements.", true, 3);
  await claire.reload();
  const changed = claire.getByRole("heading", { name: "Les conditions ont changé" });
  await expect(changed).toBeVisible();
  await expect(claire.getByText("Une nouvelle version est parue le")).toBeVisible();
  await expect(claire.getByText("Groupe Norélia")).toHaveCount(0);
  await shot(claire, "changed");
  await onPhone(claire, "changed");
  await claire.getByRole("button", { name: "Accepter et continuer" }).click();
  await expect(claire.getByRole("heading", { name: "Groupe Norélia" })).toBeVisible();
  await paul.reload();
  await paul.getByRole("button", { name: "Se déconnecter" }).click();
  await expect(paul.getByRole("button", { name: "Se connecter" })).toBeVisible();
  await expect(paul.getByRole("link", { name: "Mentions légales" })).toBeVisible();

  await page.goto(`${SITE}/administration/textes-legaux/conditions/versions`);
  await expect(page.getByText("Acceptée par 1 personne sur 3")).toBeVisible();
  await expect(page.getByText(/, par Gaëlle Bertin$/)).toHaveCount(3);
  await shot(page, "versions");
  await onPhone(page, "versions");
  await other.close();
  await third.close();
});

test("someone invited accepts, and so does a member at work", async ({ page, browser }) => {
  await page.goto(SITE);
  await page.getByLabel("E-mail").fill("gaelle@yoops.test");
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
  await page.getByRole("button", { name: "Accepter et continuer" }).click();
  await expect(page.getByRole("button", { name: "Accepter et continuer" })).toBeHidden();
  const token = await tokenOf(page);
  type Profile = { customers: { id: string }[]; tenants: { id: string }[] };
  const { customers } = await call<Profile>(token, "POST", "/auth/customers", { name: "Yoops" });
  const customer_id = customers[0]!.id;
  const [server] = await call<{ id: string }[]>(token, "GET", "/auth/servers");
  const resources = { server_id: server!.id, limits: null };
  await call(token, "PUT", `/auth/customers/${customer_id}/resources`, resources);
  await call(token, "POST", "/auth/tenants", { name: "Atelier", customer_id });
  const tenants = async () => (await call<Profile>(token, "GET", "/auth/me")).tenants.length;
  await expect.poll(tenants).toBe(1);

  const invitation = await call<{ token: string }>(
    token,
    "POST",
    `/auth/customers/${customer_id}/invitations`,
    { email: "zoe@yoops.test" },
  );
  const context = await browser.newContext({ locale: "fr-FR" });
  const zoe = await context.newPage();
  await zoe.goto(`${SITE}/invitation#${invitation.token}`);
  await zoe.getByLabel("Votre nom").fill("Zoé Petit");
  await zoe.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await expect(zoe.getByLabel(ACCEPT)).not.toBeChecked();
  await shot(zoe, "invitation");
  await zoe.getByRole("button", { name: "Créer mon accès" }).click();
  await expect(zoe.getByRole("alert")).toContainText("Acceptez les conditions");
  await zoe.getByLabel(ACCEPT).check();
  await zoe.getByRole("button", { name: "Créer mon accès" }).click();
  await expect(zoe.getByRole("heading", { name: "Yoops" })).toBeVisible();
  await context.close();

  // At work in a company when another version comes.
  await page.goto(`${SITE}/atelier/comptes`);
  await page.getByRole("link", { name: "Nouveau compte" }).first().click();
  const name = page.getByLabel("Nom").first();
  await name.fill("Brasserie Durand");
  const second = await page.context().newPage();
  await publishAgain(second, "# Objet\nEncore.", true, 4);
  await second.close();
  await page.getByRole("button", { name: "Créer le compte" }).click();
  const asked = page.getByRole("dialog", { name: "Les conditions ont changé" });
  await expect(asked).toBeVisible();
  await shot(page, "member");
  await asked.getByRole("button", { name: "Accepter et continuer" }).click();
  await expect(asked).toBeHidden();
  await expect(name).toHaveValue("Brasserie Durand");
});
