import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";
import { startGit } from "./git.ts";
import { copiesOn } from "./norelia.ts";
import { information, layoutOf, placed, section } from "./screens.ts";
import { startEmpty } from "./server.ts";
import { FILL, FILL_PATH, find, LOOKUP, postal, type Site, sms, startSite } from "./site.ts";

// A CRM of its own: the others do not contact this machine.
const ADDRESS = "127.0.0.1:3131";
const HOME = `http://${ADDRESS}`;
// On a slow computer, a page can be long to come.
const SLOW = { timeout: 30_000 };

let stop: () => void;
let git: Awaited<ReturnType<typeof startGit>>;
let site: Site;

test.beforeAll(async () => {
  site = await startSite();
  git = await startGit();
  stop = await startEmpty("services_delivered", ADDRESS, {
    CRM_PUBLIC_URL: HOME,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(() => {
  stop();
  git.stop();
  site.stop();
});

const { norelia, pageOf } = copiesOn(HOME, () => git);

const gridOf = (page: Page) => page.locator(".pg");

test("nothing leaves a test nor a production unless someone says so", async ({ browser }) => {
  test.slow();
  const all = await norelia();
  const { claire, copy, production } = all;
  await postal(all, site);
  const recette = `${HOME}/${copy.slug}`;
  const page = await pageOf(browser, all.token);
  const failures: string[] = [];
  page.on("pageerror", (error) => failures.push(error.message));

  // From a test, a service that sends only gives its example.
  const sending = await claire<{ id: string }>(copy.id, "POST", "/services", sms());
  await page.goto(`${recette}/objets/services/${sending.id}`);
  const attempt = page.getByRole("region", { name: "Essayer" });
  await attempt.getByLabel("Numéro").fill("0601020304", SLOW);
  await attempt.getByLabel("Message").fill("Bonjour");
  await expect(attempt.getByText(/^En test, rien ne part vraiment\./)).toBeVisible();
  // What would leave is there before anything does.
  await expect(attempt.getByText("Conforme au contrat.")).toBeVisible();
  await expect(attempt.getByText('"to": "0601020304"')).toBeVisible();
  const answer = page.getByRole("region", { name: "Réponse" });
  await attempt.getByRole("button", { name: "Essayer" }).click();
  await expect(attempt.getByText("Rien n'est parti : c'est la réponse annoncée par le contrat.")).toBeVisible();
  await expect(answer.getByRole("definition")).toHaveText("exemple-1");
  expect(site.state.calls).toEqual([]);
  // Even if this is long to save, the call waits for it.
  await page.route("**/live", async (route) => {
    await new Promise((later) => setTimeout(later, 1000));
    await route.continue();
  });
  await attempt.getByRole("checkbox", { name: "Appeler le vrai service depuis ce test" }).click();
  await expect(attempt.getByText(/^En test, rien ne part vraiment\./)).toHaveCount(0);
  await attempt.getByRole("button", { name: "Essayer" }).click();
  await expect(attempt.getByText("Le site a répondu.")).toBeVisible();
  await expect(answer.getByRole("definition")).toHaveText("sent-1");
  expect(site.state.calls).toEqual(['POST /sms {"text":"Bonjour","to":"0601020304"}']);

  // A form has the services that it ticks called, and never sees their key.
  const finding = await claire<{ id: string }>(
    copy.id,
    "POST",
    "/services",
    find(),
  );
  const key = { access_key: site.state.key };
  await claire(copy.id, "PUT", `/services/${finding.id}/key`, key);
  await claire(copy.id, "PUT", FILL_PATH, FILL);
  const { id } = await claire<{ id: string }>(copy.id, "POST", "/widgets/forms", LOOKUP);
  await page.goto(`${recette}/objets/formes/${id}`);
  const right = gridOf(page).getByRole("checkbox", { name: "Appeler « Trouver une adresse »" });
  await expect(right).toBeChecked(SLOW);
  await expect(gridOf(page).getByText('call("m_postal:find_address", { text: "…" })')).toBeVisible();
  const { key: widget } = await claire<{ key: string }>(copy.id, "POST", "/widgets", {
    labels: { fr: "Recherche" },
    component: "m_postal:lookup",
    object: "account",
    definition: { places: { label: information("name") } },
  });
  const layout = layoutOf([section("top", "full", [placed(widget)])]);
  await claire(copy.id, "PUT", "/widgets/screens/account/layout", layout);
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Adresses" });
  const account = { name: "Aciéries Durand", status: "customer" };
  const there = await claire<{ id: string }>(copy.id, "POST", "/accounts", account);
  await page.goto(`${recette}/comptes/${there.id}`);
  const frame = page.frameLocator(".form-frame");
  await expect(frame.getByText("12 quai des Belges / 12 quai du Port")).toBeVisible(SLOW);

  // The production waits for an administrator to accept what leaves, and for its own key.
  const update = `${HOME}/${production.slug}/reglages/environnements/${copy.id}/production`;
  await page.goto(update);
  const put = page.getByRole("button", { name: "Mettre en production", exact: true });
  await expect(put).toHaveAttribute("aria-disabled", "true", SLOW);
  const accepts = page.getByRole("region", { name: "Trouver une adresse" });
  await expect(accepts.getByText("Le module « Adresses postales » appelle un service extérieur.")).toBeVisible();
  await expect(accepts).toContainText(site.state.url.replace("http://", ""));
  await expect(accepts).toContainText("Texte cherché");
  await expect(accepts.getByText('{ "q": $.text }')).toBeVisible();
  await expect(accepts.getByLabel("Clé d'accès")).toHaveValue("");
  await accepts.getByRole("checkbox", { name: "J'accepte cet envoi" }).check();
  await expect(put).toHaveAttribute("aria-disabled", "true");
  await page
    .getByRole("region", { name: "Envoyer un SMS" })
    .getByRole("checkbox", { name: "J'accepte cet envoi" })
    .check();
  await page.getByRole("checkbox", { name: "J'accepte ce code et ce qu'il peut faire" }).check();
  await expect(page.getByText("Appeler « Trouver une adresse »")).toBeVisible();
  await expect(put).not.toHaveAttribute("aria-disabled", "true");
  await put.click();
  type Shown = { update: { ended_at: string | null; failure: unknown } | null };
  const ended = async () =>
    (await claire<Shown>(production.id, "GET", "/environments")).update?.ended_at ?? null;
  await expect.poll(ended, { timeout: 90_000 }).not.toBeNull();

  // Without its key, it does not go: its settings say so, and an administrator gives it there.
  const calls = site.state.calls.length;
  const here = await claire<{ id: string }>(production.id, "POST", "/accounts", account);
  await page.goto(`${HOME}/${production.slug}/comptes/${here.id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click(SLOW);
  const entry = page.getByRole("dialog");
  const search = entry.getByLabel("Adresse", { exact: true });
  await search.fill("12 quai");
  await expect(entry.getByText(/^La recherche ne répond pas\./)).toBeVisible();
  expect(site.state.calls.length).toBe(calls);
  await page.goto(`${HOME}/${production.slug}/objets/services/${finding.id}`);
  await expect(page.getByText("La clé d'accès manque dans cet environnement.").first()).toBeVisible(SLOW);
  await gridOf(page).getByLabel("Clé d'accès", { exact: true }).fill(site.state.key);
  await gridOf(page).getByRole("button", { name: "Enregistrer la clé" }).click();
  await expect(gridOf(page).getByText("Clé d'accès enregistrée.")).toBeVisible();
  await expect(page.getByText("La clé d'accès manque dans cet environnement.")).toHaveCount(0);
  await page.goto(`${HOME}/${production.slug}/comptes/${here.id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click(SLOW);
  await search.fill("12 quai");
  await expect(entry.getByRole("list", { name: "Propositions" }).getByRole("button")).toHaveCount(2);

  // What it sends changes: it is asked again, with what it was.
  await claire(copy.id, "POST", "/environments/batch");
  type Detail = { version: string };
  const { version } = await claire<Detail>(copy.id, "GET", `/services/${finding.id}`);
  const next = find();
  next.definition.parameters = `{ "q": $.text + " France" }`;
  await claire(copy.id, "PUT", `/services/${finding.id}?version=${version}`, { ...next, confirmed: true });
  await claire(copy.id, "POST", "/environments/batch/close", { name: "Texte et ville" });
  await page.goto(update);
  await expect(accepts.getByText("Ce que ce service envoie a changé : il faut l'accepter de nouveau.")).toBeVisible(SLOW);
  await expect(accepts.getByText('{ "q": $.text + " France" }')).toBeVisible();
  await accepts.getByText("Avant ce changement").click();
  await expect(accepts.getByText('{ "q": $.text }', { exact: true })).toBeVisible();
  await expect(accepts.getByLabel("Clé d'accès")).toHaveCount(0);
  await expect(put).toHaveAttribute("aria-disabled", "true");

  // Another company sees none of it.
  type Profile = { customers: { id: string }[]; tenants: { id: string; name: string; slug: string }[] };
  const { customers } = await claire<Profile>("", "GET", "/auth/me");
  await claire("", "POST", "/auth/tenants", { customer_id: customers[0]!.id, name: "Autre" });
  let other: Profile["tenants"][number] | undefined;
  await expect
    .poll(async () => {
      other = (await claire<Profile>("", "GET", "/auth/me")).tenants.find(({ name }) => name === "Autre");
      return Boolean(other);
    }, SLOW)
    .toBe(true);
  const theirs = await claire<{ id: string }>(other!.id, "POST", "/accounts", account);
  await page.goto(`${HOME}/${other!.slug}/comptes/${theirs.id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click(SLOW);
  await expect(entry.getByLabel("Ville")).toBeVisible();
  // It still has the service of the CRM, and not this one.
  const received = site.state.calls.length;
  await search.fill("12 quai");
  await expect(entry.getByText(/^La recherche ne répond pas\./)).toBeVisible();
  expect(site.state.calls.length).toBe(received);
  await page.goto(`${HOME}/${other!.slug}/objets/services/${finding.id}`);
  await expect(page).toHaveURL(new RegExp(`/${other!.slug}/objets`), SLOW);
  await expect(page.getByText("Trouver une adresse")).toHaveCount(0);

  // The frame of a form has no session: only this test tries to put one there.
  expect(failures.filter((message) => !message.includes("'localStorage'"))).toEqual([]);
  await page.close();
});
