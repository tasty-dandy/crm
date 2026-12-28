import { execFileSync } from "node:child_process";
import { expect, test } from "./company.ts";
import { DATABASE_URL } from "./environment.ts";

/** No module listens to events yet: one that failed is made up. */
function fail(tenant: string) {
  const sql = `
    BEGIN;
    SELECT set_config('app.tenant_id', '${tenant}', true);
    INSERT INTO kernel.deliveries
        (tenant_id, listener, event_id, object_id, attempts, set_aside_at, error)
    SELECT tenant_id, 'sales.next', id, entity_id, 6, now(),
           '{"code": "conflict", "reason": "record_changed"}'
    FROM kernel.events WHERE kind = 'account.created';
    COMMIT;`;
  execFileSync("psql", [DATABASE_URL, "-q", "-v", "ON_ERROR_STOP=1", "-c", sql]);
}

test("a failed reaction is seen and tried again by an administrator", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  await admin.account("Brasserie");
  await admin.open(page, "reglages");
  await expect(page.getByRole("region", { name: "Types d'adresse" })).toBeVisible();
  const section = page.getByRole("region", { name: "Réactions en échec" });
  await expect(section).toHaveCount(0);

  fail(company.id);
  await page.reload();
  await expect(section).toContainText("Compte : Création");
  await expect(section).toContainText("Quelqu'un d'autre a modifié cette fiche entre-temps.");
  await section.getByRole("button", { name: "Réessayer" }).click();
  await expect(section).toHaveCount(0);
});
