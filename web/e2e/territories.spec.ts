import { expect, test } from "./company.ts";

test("the company chooses the sizes of its cells on the map of its country", async ({
  page,
  company,
}) => {
  const admin = await company.admin();
  const elsewhere: string[] = [];
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (/^https?:$/.test(url.protocol) && url.hostname !== "127.0.0.1") elsewhere.push(url.href);
  });
  const refused: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error") refused.push(message.text());
  });
  await admin.open(page, "reglages");
  const card = page.getByRole("region", { name: "Taille des cases" });
  await card.scrollIntoViewIfNeeded();
  await expect(card.getByLabel("La plus grande")).toHaveValue("4");
  await expect(card.getByLabel("La plus petite")).toHaveValue("9");
  await expect(card.getByRole("row", { name: /^5 253/ })).toContainText("Une grande ville");
  await expect(card.locator(".world-map")).toHaveAttribute("data-state", "ready");
  await expect(card.getByRole("heading", { name: "France, le pays de référence" })).toBeVisible();
  await expect(card.getByText(/cases du niveau 4.*elle en contient 16\s807 du niveau 9/)).toBeVisible();

  // The map follows before anything is saved.
  await card.getByLabel("La plus petite").selectOption("7");
  await expect(card.getByText(/elle en contient 343 du niveau 7/)).toBeVisible();
  // Closer, smaller cells.
  for (let step = 0; step < 3; step++) await card.getByRole("button", { name: "Agrandir" }).click();
  await expect(card.getByText(/cases du niveau [56]/)).toBeVisible();

  await card.getByLabel("La plus petite").selectOption("3");
  await expect(card.getByText("La plus petite case ne peut pas être plus grande")).toBeVisible();
  await card.getByLabel("La plus petite").selectOption("8");
  await card.getByRole("button", { name: "Enregistrer" }).click();
  await expect(card.getByRole("button", { name: "Enregistré" })).toBeVisible();
  await page.reload();
  await expect(card.getByLabel("La plus petite")).toHaveValue("8");
  expect(elsewhere).toEqual([]);
  expect(refused).toEqual([]);
});

type Zone = [code: string, name: string, people: number, west: number, south: number, size: number];

/** Squares, as GeoJSON. */
function contours(...zones: Zone[]) {
  const features = zones.map(([code, nom, habitants, west, south, size]) => {
    const [east, north] = [west + size, south + size];
    const ring = [[west, south], [east, south], [east, north], [west, north], [west, south]];
    return {
      type: "Feature",
      properties: { code, nom, habitants, couleur: "bleu" },
      geometry: { type: "Polygon", coordinates: [ring] },
    };
  });
  const text = JSON.stringify({ type: "FeatureCollection", features });
  return { name: "zones.geojson", mimeType: "application/geo+json", buffer: Buffer.from(text) };
}

const CENTRE: Zone = ["A", "Centre", 300_000, -1.6, 47.2, 0.1];

test("a file of contours becomes zones, and an address knows its own", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  await admin.open(page, "territoire");
  const bring = page.getByLabel("Apporter un fichier de contours");
  const input = page.locator('input[type="file"]');
  await expect(bring.first()).toBeVisible();
  await input.setInputFiles({ name: "x.geojson", mimeType: "text/plain", buffer: Buffer.from("rien") });
  await expect(page.getByRole("alert")).toContainText("GeoJSON");

  // B is beside, C is over A, and D is smaller than any cell.
  const tiny: Zone = ["D", "Kiosque", 1, -1.3, 47.3, 0.00001];
  await input.setInputFiles(
    contours(CENTRE, ["B", "Est", 20_000, -1.5, 47.2, 0.1], ["C", "Île", 5_000, -1.57, 47.22, 0.03], tiny),
  );
  await expect(page.getByRole("heading", { name: "zones", level: 1 })).toBeVisible();
  await expect(page.getByLabel("Ce que devient code")).toHaveValue("identifier");
  await expect(page.getByLabel("Ce que devient nom", { exact: true })).toHaveValue("title");
  await page.getByLabel("Ce que devient couleur").selectOption("none");
  await page.getByLabel("Nom de habitants dans le CRM").fill("Habitants");
  await page.getByLabel("Référentiel").fill("Nos zones");
  await page.getByLabel("Source (facultatif)").fill("Notre fichier, 2027");
  await page.getByLabel("Mention obligatoire (facultatif)").fill("© Norélia");

  const before = page.getByRole("region", { name: "Avant d'enregistrer" });
  await expect(before.getByRole("row", { name: "Prêtes 1" })).toBeVisible({ timeout: 30_000 });
  await expect(before.getByRole("row", { name: "Se chevauchent 2" })).toBeVisible();
  await expect(before.getByRole("row", { name: "Trop petites pour le niveau 1" })).toBeVisible();
  for (const map of await page.locator(".world-map").all()) {
    await expect(map).toHaveAttribute("data-state", "ready");
  }
  await expect(page.getByText(/Cases de niveau \d\./)).toBeVisible();

  await before.getByRole("button", { name: "Voir les 3 zones" }).click();
  const problems = page.getByRole("region", { name: "Les zones à regarder" });
  await expect(problems.getByText("Kiosque")).toBeVisible();
  await problems.getByLabel("Qui l'emporte entre Centre et Île").selectOption({ label: "Île l'emporte" });
  await before.getByRole("button", { name: "Enregistrer les 3" }).click();

  await expect(page.getByRole("heading", { name: "Nos zones", level: 1 })).toBeVisible();
  await expect(page.getByText("© Norélia")).toBeVisible();
  const zones = page.getByRole("region", { name: "Zones" });
  await expect(zones.getByRole("row", { name: /^A Centre 300\s000/ })).toBeVisible();
  await zones.getByLabel("Chercher une zone").fill("île");
  await expect(zones.getByRole("row")).toHaveCount(2);

  // The next version: B is gone, and E is there.
  await page.locator('input[type="file"]').setInputFiles(contours(CENTRE, ["E", "Sud", 7, -1.6, 47.1, 0.1]));
  await expect(before.getByText("1 nouvelle")).toBeVisible({ timeout: 30_000 });
  await expect(before.getByText("2 disparues : Est, Île")).toBeVisible();
  await expect(page.getByLabel("Nom de habitants dans le CRM")).toHaveValue("Habitants");
  await page.getByRole("button", { name: "Abandonner ce fichier" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Abandonner ce fichier" }).click();
  await expect(zones.getByRole("row", { name: /^B Est/ })).toBeVisible();

  await page.getByRole("button", { name: "Supprimer" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Supprimer" }).click();
  await expect(page.getByRole("heading", { name: "Territoire", level: 1 })).toBeVisible();
  await expect(page.getByRole("table")).toHaveCount(0);
});

test("the position of an address is given by hand", async ({ page, company }) => {
  const admin = await company.admin();
  const account = await admin.account("Brasserie du Quai");
  await admin.open(page, `comptes/${account.id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Adresse", { exact: true }).fill("Quai de la Fosse");
  await dialog.getByLabel("Ville").fill("Nantes");
  await dialog.getByLabel("Latitude (facultatif)").fill("47,2");
  await dialog.getByRole("button", { name: "Placer sur la carte" }).click();
  const map = dialog.locator(".world-map");
  await expect(map).toHaveAttribute("data-state", "ready");
  await map.click({ position: { x: 200, y: 200 } });
  await expect(dialog.getByLabel("Longitude (facultatif)")).not.toHaveValue("");
  await dialog.getByLabel("Latitude (facultatif)").fill("47.2");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(dialog).toBeHidden();
  type Address = { latitude: number; longitude: number; is_position_outdated: boolean };
  const kept = await admin.api<{ addresses: Address[] }>("GET", `/accounts/${account.id}`);
  const [first] = kept.addresses;
  expect(first).toMatchObject({ latitude: 47.2, is_position_outdated: false });

  await page.getByRole("button", { name: "Quai de la Fosse", exact: true }).click();
  await dialog.getByLabel("Adresse", { exact: true }).fill("Place Royale");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(page.getByText("Position à revoir")).toBeVisible();
});
