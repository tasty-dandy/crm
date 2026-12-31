import { Company, expect, PASSWORD, test } from "./company.ts";

test("joining with an invitation", async ({ page, company }) => {
  const email = `claire@${company.slug}.test`;
  const link = company.inviteAdmin(email);
  await page.goto(link);
  await expect(page.getByRole("heading", { name: "Rejoignez Norélia" })).toBeVisible();
  await expect(page.getByText(email)).toBeVisible();
  await page.getByLabel("Votre nom").fill("Claire Morvan");
  await page.getByLabel("Choisissez un mot de passe").fill(PASSWORD);
  await page.getByRole("button", { name: "Créer mon compte" }).click();
  await expect(page.getByText("Votre premier client vous attend")).toBeVisible();
  await expect(page).toHaveURL(`/${company.slug}/comptes`);

  await page.goto("/");
  await page.goto(link);
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(page.getByText("Demandez un nouveau lien")).toBeVisible();
});

test("signing in leads to the page asked for", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Quai");
  await page.goto(`/${company.slug}/comptes/${id}`);
  await expect(page.getByRole("heading", { name: "Norélia" })).toBeVisible();
  await page.getByLabel("E-mail").fill(admin.email);
  await page.getByLabel("Mot de passe", { exact: true }).fill("un autre mot de passe");
  await page.getByRole("button", { name: "Se connecter" }).click();
  await expect(page.getByRole("alert")).toContainText("E-mail ou mot de passe incorrect.");
  await expect(page.getByLabel("E-mail")).toHaveValue(admin.email);

  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();

  await page.getByRole("button", { name: "Se déconnecter" }).click();
  await expect(page.getByLabel("E-mail")).toBeVisible();
  await page.reload();
  await expect(page.getByLabel("E-mail")).toBeVisible();
});

test("choosing between companies", async ({ page, company, request }) => {
  const admin = await company.admin();
  await admin.account("Client de Norélia");
  const other = new Company(request, "Atelier Brun");
  await other.join(other.inviteAdmin(admin.email), "", admin.email);

  await admin.open(page, "comptes");
  await expect(page.getByText("Client de Norélia")).toBeVisible();
  await page.getByRole("link", { name: "Norélia, changer d'entreprise" }).click();
  await expect(page.getByRole("heading", { name: "Bonjour Claire" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Créer une entreprise" })).toHaveCount(0);
  await page.getByRole("link", { name: "Atelier Brun" }).click();
  await expect(page.getByText("Votre premier client vous attend")).toBeVisible();
});

test("a company out of reach does not close the others", async ({ page, company, request }) => {
  const admin = await company.admin();
  const other = new Company(request, "Atelier Brun");
  await other.join(other.inviteAdmin(admin.email), "", admin.email);
  company.close();
  await admin.open(page, "comptes");
  await expect(page.getByText("Cette entreprise est indisponible pour le moment.")).toBeVisible();
  await page.getByRole("link", { name: "Voir mes entreprises" }).click();
  await expect(page.getByRole("link", { name: "Norélia" })).toContainText("Indisponible");
  await expect(page.getByRole("link", { name: "Atelier Brun" })).toContainText("Administrateur");
  await page.getByRole("link", { name: "Atelier Brun" }).click();
  await expect(page.getByText("Votre premier client vous attend")).toBeVisible();
});

test("addresses that lead nowhere", async ({ page, company, request }) => {
  await page.goto("/entreprise-inconnue/comptes");
  await expect(page.getByRole("heading", { name: "Adresse inconnue" })).toBeVisible();
  const admin = await company.admin();
  await admin.open(page, "nulle-part");
  await expect(page.getByRole("heading", { name: "Cette page n'existe pas" })).toBeVisible();
  await page.goto(`/${company.slug}/comptes/${admin.id}`);
  await expect(page.getByRole("heading", { name: "Compte introuvable" })).toBeVisible();
  const other = new Company(request, "Atelier Brun");
  await page.goto(`/${other.slug}`);
  await expect(page.getByRole("heading", { name: "Accès impossible" })).toBeVisible();
});

test("signing out applies to the other tabs", async ({ page, company, context }) => {
  const admin = await company.admin();
  await admin.open(page, "comptes");
  const second = await context.newPage();
  await second.goto(`/${company.slug}/comptes`);
  await expect(second.getByRole("heading", { name: "Comptes" })).toBeVisible();
  await page.getByRole("button", { name: "Se déconnecter" }).click();
  await expect(second.getByLabel("E-mail")).toBeVisible();
});

test("showing the password", async ({ page }) => {
  await page.goto("/entreprise-inconnue");
  const password = page.getByLabel("Mot de passe", { exact: true });
  await password.fill(PASSWORD);
  await page.getByRole("button", { name: "Afficher la saisie" }).click();
  await expect(password).toHaveAttribute("type", "text");
  await page.getByRole("button", { name: "Masquer la saisie" }).click();
  await expect(password).toHaveAttribute("type", "password");
});

test("coming back from the service leaves the password", async ({ page }) => {
  // Shown by a slow or broken service: the person goes back.
  const found = { tenant_id: "t", tenant: "Norélia", provider_id: "p", provider: "Norélia ID" };
  await page.route("**/api/auth/oidc/find", (route) => route.fulfill({ json: [found] }));
  let starts = 0;
  await page.route("**/api/auth/oidc/start", (route) => {
    starts += 1;
    const authorization_url = "http://127.0.0.1:3100/inscription?state=s";
    return route.fulfill({ json: { authorization_url, flow_token: "f" } });
  });
  await page.goto("/");
  const email = page.getByLabel("E-mail");
  await email.fill("claire@norelia.fr");
  await email.press("Tab");
  await expect(page).toHaveURL(/inscription/);
  await page.goto("/");
  await email.fill("claire@norelia.fr");
  await email.press("Tab");
  await expect(page.getByRole("button", { name: "Continuer avec Norélia ID" })).toBeVisible();
  await expect(page.getByLabel("Mot de passe", { exact: true })).toBeFocused();
  expect(starts).toBe(1);
});
