import { randomUUID } from "node:crypto";
import { type Company, expect, PASSWORD, test } from "./company.ts";

/** Someone with a customer account, and a company that is not finished. */
async function founder(company: Company) {
  const claire = await company.admin();
  const customer = randomUUID();
  company.system(`
    INSERT INTO system.customers (id, name, created_by)
    VALUES ('${customer}', 'Groupe Norélia', '${claire.id}');
    INSERT INTO system.customer_admins (customer_id, user_id)
    VALUES ('${customer}', '${claire.id}');
    INSERT INTO system.customer_resources (customer_id, server_id, tenants, space_gb)
    SELECT '${customer}', id, 1, 50 FROM system.servers WHERE host IS NULL;`);
  const name = `Maison ${randomUUID().slice(0, 8)}`;
  const id = randomUUID();
  const begin = (failure: string | null) =>
    company.system(`
      BEGIN;
      SELECT set_config('app.tenant_id', '${id}', true),
             set_config('app.actor', 'test', true),
             set_config('app.operation_id', gen_random_uuid()::text, true);
      INSERT INTO system.tenants (id, name, slug, server_id, database_name, customer_id)
      SELECT '${id}', '${name}', system.free_slug('${name}'), id, 'e2e_${id.replaceAll("-", "")}',
             '${customer}'
      FROM system.servers WHERE host IS NULL;
      INSERT INTO system.creations (tenant_id, founder_id, culture, failure)
      VALUES ('${id}', '${claire.id}', 'fr-FR', ${failure ? `'${failure}'` : "NULL"});
      INSERT INTO system.events (kind, version, entity_id) VALUES ('tenant.created', 1, '${id}');
      COMMIT;`);
  return { claire, name, slug: name.toLowerCase().replace(" ", "-"), begin };
}

test("a company is entered as soon as it is ready", async ({ page, company }) => {
  const { claire, name, slug, begin } = await founder(company);
  begin(null);
  await claire.open(page, "../");
  const waiting = page.getByRole("status").filter({ hasText: name });
  await expect(waiting).toContainText("Création en cours");
  await expect(page.getByText("la création continue")).toBeVisible();
  // Something else does not get in the way.
  await expect(page.getByRole("button", { name: "Créer une entreprise" })).toHaveCount(0);
  // The program takes it up by itself.
  await expect(page).toHaveURL(new RegExp(`/${slug}/reglages$`), { timeout: 15_000 });
});

test("a creation that failed is tried again", async ({ page, company }) => {
  const { claire, name, slug, begin } = await founder(company);
  begin("unreachable");
  await claire.open(page, "../");
  // It holds the only place until it is given up.
  await expect(page.getByText("1 sur 1")).toBeVisible();
  await expect(page.getByText(/a atteint sa limite\s: 1 entreprise\./)).toBeVisible();
  await expect(page.getByRole("alert")).toContainText(`${name}La création n'a pas abouti.`);
  await expect(page.getByText("Le serveur n'a pas répondu.")).toBeVisible();
  await page.getByRole("button", { name: "Réessayer" }).click();
  await expect(page).toHaveURL(new RegExp(`/${slug}/reglages$`));
});

test("a creation that failed is given up", async ({ page, company }) => {
  const { claire, name, begin } = await founder(company);
  begin("unexpected");
  // Also told when signing in.
  await page.goto("/");
  await page.getByLabel("E-mail").fill(claire.email);
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
  await expect(page.getByRole("alert")).toContainText(name);
  await expect(page.getByText("Le serveur n'a pas répondu.")).toHaveCount(0);
  await page.getByRole("button", { name: "Abandonner" }).click();
  await expect(page.getByText(name)).toHaveCount(0);
  await expect(page.getByText("0 sur 1")).toBeVisible();
});
