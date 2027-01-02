import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, PASSWORD, test } from "./company.ts";
import { startEmpty } from "./server.ts";

const ADDRESS = "127.0.0.1:3190";
const SITE = `http://${ADDRESS}`;
const KEY = "crm-key";

/** Stands in for an online storage. Signatures are the business of a library. */
async function startStorage() {
  const files = new Map<string, Buffer>();
  const state = { address: "" };
  const server = createServer((request, response) => {
    const asked = new URL(request.url!, "http://storage");
    const sent: Buffer[] = [];
    request.on("data", (chunk) => sent.push(chunk));
    request.on("end", () => {
      const answer = (status: number, body?: Buffer) => {
        response.writeHead(status, { etag: '"part"' });
        response.end(body);
      };
      if (!asked.searchParams.get("X-Amz-Credential")?.startsWith(`${KEY}/`)) return answer(403);
      if (request.method === "PUT") {
        files.set(asked.pathname, Buffer.concat(sent));
        return answer(200);
      }
      if (request.method === "DELETE") {
        files.delete(asked.pathname);
        return answer(204);
      }
      const file = files.get(asked.pathname);
      return file ? answer(200, file) : answer(404);
    });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  state.address = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return Object.assign(state, { stop: () => server.close() });
}

let stop: () => Promise<void>;
let storage: Awaited<ReturnType<typeof startStorage>>;

test.beforeAll(async () => {
  storage = await startStorage();
  stop = await startEmpty("backups", ADDRESS, {
    CRM_PUBLIC_URL: SITE,
    CRM_SECRET_KEY: "ab".repeat(32),
    CRM_OIDC_ALLOW_PRIVATE_NETWORK: "true",
  });
});

test.afterAll(async () => {
  storage.stop();
  await stop();
});

test("whoever administers the CRM says when and where backups go", async ({ page }) => {
  const gaelle = { name: "Gaëlle Bertin", email: "gaelle@crm.test", password: PASSWORD };
  const made = await page.request.post(`${SITE}/api/auth/setup`, { data: gaelle });
  expect(made.ok()).toBe(true);
  await page.goto(`${SITE}/administration`);
  await page.getByLabel("E-mail").fill(gaelle.email);
  await page.getByLabel("Mot de passe", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Se connecter" }).click();
  await page.getByRole("link", { name: "Sauvegardes" }).click();
  await expect(page.getByRole("heading", { name: "Sauvegardes", level: 1 })).toBeVisible();

  await expect(page.getByLabel("Chaque nuit à")).toHaveValue("2");
  await page.getByLabel("Garder").selectOption("60 jours");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(page.getByRole("button", { name: "Enregistré", exact: true })).toBeVisible();
  await page.reload();
  await expect(page.getByLabel("Garder")).toHaveValue("60");

  // The storage is tried before anything is kept.
  await expect(page.getByText("Pas de second emplacement.")).toBeVisible();
  await page.getByLabel("Adresse du stockage").fill(storage.address);
  await page.getByLabel("Espace").fill("backups");
  await page.getByLabel("Région").fill("eu-west");
  await page.getByLabel("Identifiant de la clé").fill("une-autre");
  await page.getByLabel("Secret", { exact: true }).fill("le-secret");
  await page.getByRole("button", { name: "Enregistrer et essayer" }).click();
  await expect(page.getByText("Le service refuse la clé d'accès.")).toBeVisible();
  await expect(page.getByText("Rien n'a été enregistré.")).toBeVisible();
  await page.getByLabel("Identifiant de la clé").fill(KEY);
  await page.getByRole("button", { name: "Enregistrer et essayer" }).click();
  await expect(page.getByLabel("Nouveau secret")).toHaveValue("");
  await expect(page.getByText("Pas de second emplacement.")).toBeHidden();

  // Never green while the second place does not have them.
  const shown = async (failure: object | null) => {
    await page.route("**/api/auth/backups", async (route) => {
      const settings = await (await route.fetch()).json();
      settings.last = { made_at: new Date().toISOString(), companies: 2, bytes: 2_000_000 };
      Object.assign(settings.storage, { failure, waiting: failure ? 3 : 0 });
      await route.fulfill({ json: settings });
    });
    await page.reload();
  };
  const allGood = page.getByText("Toutes les entreprises sont sauvegardées.");
  await shown({ reason: "storage_secret_unreadable" });
  await expect(page.getByText("sauvegardées, mais pas au second emplacement.")).toBeVisible();
  await expect(page.getByText("saisissez de nouveau le secret ci-dessous.")).toBeVisible();
  await expect(allGood).toBeHidden();
  await page.unroute("**/api/auth/backups");
  await shown(null);
  await expect(allGood).toBeVisible();
  await page.unroute("**/api/auth/backups");
  await page.reload();

  await page.getByRole("button", { name: "Ne plus utiliser" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Ne plus utiliser" }).click();
  await expect(page.getByText("Pas de second emplacement.")).toBeVisible();
  await expect(page.getByLabel("Secret", { exact: true })).toHaveValue("");
});
