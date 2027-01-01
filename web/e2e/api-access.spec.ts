import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

const row = (page: Page, text: string) => page.getByRole("listitem").filter({ hasText: text });
const box = (page: Page, name: string) => page.getByRole("checkbox", { name, exact: true });

test("a person makes access profiles out of their own rights", async ({
  page,
  company,
  browser,
  baseURL,
}) => {
  const claire = await company.admin();
  const given = ["accounts.read", "accounts.write", "accounts.archive", "contacts.read"];
  const paul = await company.member(claire, "Paul Renaud", given);
  const name = page.getByLabel("Nom", { exact: true });
  const heading = page.getByRole("heading", { name: "Accès API", exact: true });
  const link = page.getByRole("link", { name: "Accès API" });

  // Nothing of it without the right, even by its address.
  await paul.open(page, "acces-api");
  await expect(heading).toBeVisible();
  await expect(page.getByText("Pour créer des profils d'accès, demandez l'accès")).toBeVisible();
  await expect(link).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Nouveau profil d'accès" })).toHaveCount(0);

  // The administrator gives it with a role.
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const office = await context.newPage();
  await claire.open(office, "reglages/roles");
  await office.getByRole("link", { name: "Rôle de Paul Renaud" }).click();
  await box(office, "Créer une clé d'API").check();
  await expect(box(office, "Connecter un agent")).not.toBeChecked();
  await office.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(office, "Rôle de Paul Renaud")).toContainText("Créer une clé d'API.");

  await page.goto(`/${company.slug}/comptes`);
  await link.click();
  await expect(page.getByRole("heading", { name: "Aucun profil d'accès" })).toBeVisible();
  await page.getByRole("link", { name: "Nouveau profil d'accès" }).click();

  // From all their rights, that go together as in a role.
  const read = box(page, "Comptes : voir");
  const write = box(page, "Comptes : créer et modifier");
  const archive = box(page, "Comptes : archiver");
  for (const one of [read, write, archive]) await expect(one).toBeChecked();
  await expect(box(page, "Contacts : voir")).toBeChecked();
  await expect(box(page, "Contacts : archiver")).toHaveCount(0);
  await expect(page.getByText("vous ne pouvez pas le donner")).toBeVisible();
  await expect(box(page, "Créer une clé d'API")).toHaveCount(0);
  await read.uncheck();
  await expect(write).not.toBeChecked();
  await expect(archive).not.toBeChecked();
  await archive.check();
  await expect(read).toBeChecked();
  await expect(write).not.toBeChecked();

  // Nothing typed is lost without a word.
  await page.getByRole("link", { name: "Comptes", exact: true }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Continuer la saisie" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  const submit = page.getByRole("button", { name: "Créer le profil d'accès" });
  await name.fill("Archivage");
  await submit.click();
  await expect(row(page, "Archivage")).toContainText("Comptes : voir, archiver. Contacts : voir.");

  await page.getByRole("link", { name: "Nouveau profil d'accès" }).click();
  await name.fill("Archivage");
  await read.uncheck();
  await submit.click();
  await expect(page.getByText("Un de vos profils d'accès porte déjà ce nom.")).toBeVisible();
  await expect(read).not.toBeChecked();
  await name.fill("Lecture seule");
  await box(page, "Contacts : voir").uncheck();
  await submit.click();
  await expect(page.getByText("Cochez au moins un droit")).toBeVisible();
  await read.check();
  await submit.click();
  await expect(row(page, "Lecture seule")).toContainText("Comptes : voir.");

  // A right taken back, and another one given.
  await office.getByRole("link", { name: "Rôle de Paul Renaud" }).click();
  await box(office, "Comptes : archiver").uncheck();
  await box(office, "Contacts : créer et modifier").check();
  await office.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(office, "Rôle de Paul Renaud")).toContainText("Comptes : voir, créer");
  await page.reload();
  await expect(row(page, "Archivage")).toContainText("Comptes : voir. Contacts : voir.");
  await expect(row(page, "Archivage")).toContainText(
    "Vous n'avez plus ce droit : « Comptes : archiver ».",
  );
  await expect(row(page, "Lecture seule")).not.toContainText("Vous n'avez plus");
  // The whole line opens it.
  await row(page, "Archivage").click({ position: { x: 5, y: 5 } });
  await expect(archive).toBeChecked();
  await expect(box(page, "Contacts : créer et modifier")).not.toBeChecked();
  await expect(page.getByText("« Contacts : créer et modifier ». Il n'est pas coché.")).toBeVisible();
  await archive.uncheck();
  await expect(page.getByText("Vous n'avez plus ce droit")).toHaveCount(0);
  await page.getByRole("button", { name: "Enregistrer" }).click();
  await expect(row(page, "Archivage")).not.toContainText("Vous n'avez plus");

  await page.getByRole("link", { name: "Archivage" }).click();
  await expect(archive).toHaveCount(0);
  await page.getByRole("button", { name: "Supprimer le profil d'accès…" }).click();
  const dialog = page.getByRole("dialog", { name: "Archivage" });
  await dialog.getByRole("button", { name: "Supprimer le profil d'accès" }).click();
  await expect(row(page, "Lecture seule")).toBeVisible();
  await expect(row(page, "Archivage")).toHaveCount(0);
  await context.close();
});

test("a person gives a key to an application, and cuts it off", async ({ page, company, request }) => {
  const claire = await company.admin();
  const given = ["accounts.read", "accounts.write", "api.create_key"];
  const paul = await company.member(claire, "Paul Renaud", given);
  const line = (name: string) => page.getByRole("row").filter({ hasText: name });
  const dialog = page.getByRole("dialog");

  // A key needs an access profile: making one leads back to it.
  await paul.open(page, "acces-api");
  await page.getByRole("link", { name: "Nouvelle clé d'API" }).click();
  await expect(page.getByRole("heading", { name: "Commencez par un profil" })).toBeVisible();
  await page.getByRole("link", { name: "Nouveau profil d'accès" }).click();
  await page.getByLabel("Nom", { exact: true }).fill("Saisie");
  await page.getByRole("button", { name: "Créer le profil d'accès" }).click();

  await expect(page.getByRole("heading", { name: "Nouvelle clé d'API" })).toBeVisible();
  await page.getByLabel("Nom", { exact: true }).fill("Site web");
  const end = page.getByLabel("Fin", { exact: true });
  await expect(end).toHaveValue("year");
  await expect(page.getByText("Elle marchera jusqu'au")).toBeVisible();
  await end.selectOption("À une date");
  await page.getByLabel("Dernier jour").fill("2020-01-01");
  await page.getByRole("button", { name: "Créer la clé" }).click();
  await expect(page.getByText("Choisissez aujourd'hui ou un jour à venir.")).toBeVisible();
  await end.selectOption("Sans fin");
  await page.getByRole("button", { name: "Créer la clé" }).click();
  await expect(page.getByRole("heading", { name: "Votre clé est prête" })).toBeVisible();
  const key = await page.getByLabel("Clé d'API", { exact: true }).inputValue();
  expect(key).toMatch(/^crmkey_/);

  // Shown once: nobody leaves it without knowing.
  await page.getByRole("link", { name: "Comptes", exact: true }).click();
  await expect(dialog).toContainText("ne sera plus jamais affichée");
  await dialog.getByRole("button", { name: "Rester" }).click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "J'ai copié la clé" }).click();
  await expect(line("Site web")).toContainText("Sans fin");
  await expect(line("Site web")).toContainText("jamais");
  await expect(line("Site web")).toContainText("Active");
  await expect(row(page, "Saisie")).toContainText("Utilisé par : « Site web ».");
  await expect(page.getByText(key)).toHaveCount(0);

  const headers = { Authorization: `Bearer ${key}` };
  await claire.api("POST", "/accounts", { name: "Aciéries Durand", status: "prospect" });
  const read = await request.get("/api/v1/views/accounts/records", { headers });
  expect(read.status()).toBe(200);
  expect(await read.text()).toContain("Aciéries Durand");
  // What the screens call is not for it.
  expect((await request.get("/api/accounts", { headers })).status()).toBe(403);
  await expect(page.getByRole("link", { name: "Documentation de l'API" })).toHaveAttribute(
    "href",
    "/api/v1/openapi.json",
  );

  // The profile that it uses is the only one.
  await page.reload();
  await expect(line("Site web")).not.toContainText("jamais");
  await page.getByRole("link", { name: "Saisie" }).click();
  await expect(page.getByText("Une connexion utilise ce profil : Site web.")).toBeVisible();
  await page.getByRole("button", { name: "Supprimer le profil d'accès…" }).click();
  await expect(dialog).toContainText("C'est votre dernier profil d'accès");
  await dialog.getByRole("button", { name: "Fermer" }).click();
  await page.getByRole("link", { name: "Annuler" }).click();
  await page.getByRole("link", { name: "Nouveau profil d'accès" }).click();
  await page.getByLabel("Nom", { exact: true }).fill("Lecture seule");
  await page.getByRole("button", { name: "Créer le profil d'accès" }).click();
  await page.getByRole("link", { name: "Saisie" }).click();
  await page.getByRole("button", { name: "Supprimer le profil d'accès…" }).click();
  await expect(dialog.getByLabel("Quel profil le remplace ?")).toContainText("Lecture seule");
  await dialog.getByRole("button", { name: "Supprimer le profil d'accès" }).click();
  await expect(line("Site web")).toContainText("Lecture seule");

  // Without the right any more, the keys wait, and can still be cut off.
  const roles = await claire.api<{ id: string; name: string }[]>("GET", "/roles");
  const role = roles.find(({ name }) => name === "Rôle de Paul Renaud")!;
  const less = { name: role.name, permissions: ["accounts.read"] };
  await claire.api("PUT", `/roles/${role.id}`, less);
  await page.reload();
  await expect(page.getByText("Vos clés sont suspendues")).toBeVisible();
  await expect(line("Site web")).toContainText("Suspendue");
  await expect(page.getByRole("link", { name: "Nouvelle clé d'API" })).toHaveCount(0);
  expect((await request.get("/api/v1/views", { headers })).status()).toBe(401);
  await page.getByRole("button", { name: "Couper « Site web »" }).click();
  await expect(dialog).toContainText("ne se rétablit pas");
  await dialog.getByRole("button", { name: "Couper la connexion" }).click();
  await expect(line("Site web")).toContainText("Coupée");
  await expect(page.getByRole("button", { name: "Couper « Site web »" })).toHaveCount(0);
});

test("whoever has the right sees the connections of everyone, and cuts one off", async ({
  page,
  company,
  browser,
  baseURL,
  request,
}) => {
  const claire = await company.admin();
  const given = ["accounts.read", "accounts.write", "api.create_key"];
  const paul = await company.member(claire, "Paul Renaud", given);
  const ines = await company.member(claire, "Inès Faure", ["api.manage_connections"]);
  const sam = await company.member(claire, "Sam Petit", ["accounts.read"]);
  const settings = page.getByRole("link", { name: "Réglages", exact: true });
  const title = page.getByRole("heading", { name: "Connexions API", exact: true });
  const line = (name: string) => page.getByRole("row").filter({ hasText: name });
  const dialog = page.getByRole("dialog");

  // Only an administrator can open the roles.
  await claire.open(page, "reglages/connexions-api");
  await expect(page.getByRole("heading", { name: "Aucune connexion" })).toBeVisible();
  await expect(page.getByText("cochez « Connecter un agent » ou « Créer une clé d'API »")).toBeVisible();
  await page.getByRole("link", { name: "Ouvrir les rôles" }).click();
  await expect(page.getByRole("link", { name: "Créer un rôle" })).toBeVisible();

  const profile = async (permissions: string[]) =>
    paul.api("POST", "/access-profiles", { name: permissions.join(), permissions });
  const key = async (name: string, access_profile_id: string) => {
    const input = { name, access_profile_id, end: "never" };
    return (await paul.api<{ key: string }>("POST", "/connections", input)).key;
  };
  const reading = await profile(["accounts.read"]);
  const site = await key("Site web", reading.id);
  await key("Export mensuel", reading.id);

  // Without the right, nothing of it, even by its address.
  const context = await browser.newContext(baseURL ? { baseURL } : {});
  const office = await context.newPage();
  await sam.open(office, "reglages/connexions-api");
  await expect(office.getByText("Pour gérer les connexions API, demandez l'accès")).toBeVisible();
  await expect(office.getByRole("link", { name: "Réglages", exact: true })).toHaveCount(0);
  await context.close();

  // With it, the settings open there, and nothing else of them does.
  const desk = await (await browser.newContext(baseURL ? { baseURL } : {})).newPage();
  await ines.open(desk, "reglages/membres");
  await expect(desk.getByText("Ces réglages sont réservés aux administrateurs")).toBeVisible();
  await expect(desk.getByRole("link", { name: "Rôles" })).toHaveCount(0);
  await desk.getByRole("link", { name: "Réglages", exact: true }).click();
  await expect(desk.getByRole("heading", { name: "Connexions API", exact: true })).toBeVisible();
  await expect(desk.getByRole("row").filter({ hasText: "Site web" })).toContainText("Paul Renaud");
  await expect(desk.getByText("réservés aux administrateurs")).toHaveCount(0);
  await expect(desk.getByText("2 connexions")).toBeVisible();

  await desk.getByLabel("Chercher un nom ou une personne").fill("site");
  await expect(desk.getByText("1 connexion", { exact: true })).toBeVisible();
  await desk.getByLabel("Type").selectOption("Agent");
  await expect(desk.getByRole("heading", { name: "Aucune connexion ne correspond" })).toBeVisible();
  await desk.getByRole("button", { name: "Voir toutes les connexions" }).click();
  await expect(desk.getByLabel("État")).toHaveValue("tous");
  await expect(desk.getByText("2 connexions")).toBeVisible();

  // What it can do today, then cut off: the next call is refused.
  await desk.getByRole("link", { name: "Site web" }).click();
  await expect(desk.getByText("Clé d'API de Paul Renaud, créée le")).toBeVisible();
  await expect(desk.getByText("Comptes : voir.")).toBeVisible();
  const headers = { Authorization: `Bearer ${site}` };
  expect((await request.get("/api/v1/views", { headers })).status()).toBe(200);
  await desk.getByRole("button", { name: "Couper…" }).click();
  await expect(desk.getByRole("dialog")).toContainText("Cette connexion appartient à Paul Renaud.");
  await desk.getByRole("button", { name: "Couper la connexion" }).click();
  await expect(desk.getByText("par Inès Faure")).toBeVisible();
  await expect(desk.getByText("Plus rien : elle ne marche plus.")).toBeVisible();
  await expect(desk.getByRole("button", { name: "Couper…" })).toHaveCount(0);
  expect((await request.get("/api/v1/views", { headers })).status()).toBe(401);
  await desk.context().close();

  // Someone who leaves: theirs stay readable.
  await settings.click();
  await page.getByRole("link", { name: "Connexions API" }).click();
  await expect(title).toBeVisible();
  await expect(line("Site web")).toHaveCount(0);
  await page.getByRole("button", { name: "Couper « Export mensuel »" }).click();
  await expect(dialog).toContainText("Paul Renaud");
  await dialog.getByRole("button", { name: "Annuler" }).click();
  const members = await claire.api<{ id: string; name: string }[]>("GET", "/users");
  const { id } = members.find(({ name }) => name === "Paul Renaud")!;
  await claire.api("DELETE", `/users/${id}`);
  await page.getByLabel("État").selectOption("Coupées");
  await expect(line("Site web")).toContainText("par Inès Faure");
  await expect(line("Export mensuel")).toContainText("Paul Renaud");
});

test("the owner sees who cut a key off", async ({ page, company }) => {
  const claire = await company.admin();
  const paul = await company.member(claire, "Paul Renaud", ["accounts.read", "api.create_key"]);
  const input = { name: "Lecture", permissions: ["accounts.read"] };
  const profile = await paul.api("POST", "/access-profiles", input);
  const made = await paul.api<{ connection: { id: string } }>("POST", "/connections", {
    name: "Site web",
    access_profile_id: profile.id,
    end: "never",
  });
  await claire.api("DELETE", `/connections/${made.connection.id}`);
  await paul.open(page, "acces-api");
  await expect(page.getByRole("row").filter({ hasText: "Site web" })).toContainText(
    "par Claire Morvan",
  );
});

test("a program that calls too much is refused for a minute", async ({ page, company, request }) => {
  const claire = await company.admin();
  const input = { name: "Lecture", permissions: ["accounts.read"] };
  const profile = await claire.api("POST", "/access-profiles", input);
  const made = await claire.api<{ key: string }>("POST", "/connections", {
    name: "Site web",
    access_profile_id: profile.id,
    end: "never",
  });
  const limit = page.getByLabel("Appels par minute, pour chaque connexion");
  const save = page.getByRole("button", { name: "Enregistrer" });

  await claire.open(page, "reglages/connexions-api");
  await expect(limit).toHaveValue("120");
  for (const wrong of ["", "0", "601"]) {
    await limit.fill(wrong);
    await save.click();
    await expect(page.getByText("Entre 1 et 600.")).toBeVisible();
  }
  await page.getByRole("button", { name: "Annuler" }).click();
  await expect(limit).toHaveValue("120");
  await expect(page.getByText("Entre 1 et 600.")).toHaveCount(0);
  await limit.fill("1");
  await save.click();
  await expect(page.getByText("Seuil enregistré.")).toBeVisible();

  const headers = { Authorization: `Bearer ${made.key}` };
  expect((await request.get("/api/v1/views", { headers })).status()).toBe(200);
  const refused = await request.get("/api/v1/views", { headers });
  expect(refused.status()).toBe(429);
  expect(Number(refused.headers()["retry-after"])).toBeGreaterThan(0);
  const line = page.getByRole("row").filter({ hasText: "Site web" });
  await expect(async () => {
    await page.reload();
    await expect(line).toContainText("Seuil atteint", { timeout: 1000 });
  }).toPass();
  await expect(limit).toHaveValue("1");
  await page.getByRole("link", { name: "Site web" }).click();
  await expect(page.getByText("Le seuil a été dépassé aujourd'hui : 1 appel refusé")).toBeVisible();
  // People on screen never wait.
  await page.getByRole("link", { name: "Comptes", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Comptes", exact: true })).toBeVisible();
});
