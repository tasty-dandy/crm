import type { Page } from "@playwright/test";
import { expect, test } from "./company.ts";

// On a slow computer, the diagram makes a page long to come.
const SLOW = { timeout: 20_000 };
const gridOf = (page: Page) => page.locator(".pg");
const shot = async (page: Page, name: string) => {
  const folder = process.env["SHOTS"];
  if (folder) await page.screenshot({ path: `${folder}/${name}.png`, fullPage: true });
};

/** An image of one color, as a camera would give it. */
async function image(page: Page, name: string, color: string) {
  const url = await page.evaluate((color) => {
    const canvas = Object.assign(document.createElement("canvas"), { width: 800, height: 600 });
    const drawn = canvas.getContext("2d")!;
    drawn.fillStyle = color;
    drawn.fillRect(0, 0, 800, 600);
    return canvas.toDataURL("image/png");
  }, color);
  return { name, mimeType: "image/png", buffer: Buffer.from(url.split(",")[1]!, "base64") };
}

const pdf = (name: string) => ({
  name,
  mimeType: "application/pdf",
  buffer: Buffer.from("%PDF-1.7\n%%EOF\n"),
});

test("a record has images and documents", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  const { id } = await admin.api("PUT", "/schemas/tables/accounts");
  const papers = {
    key: "papers",
    labels: { fr: "Contrat signé" },
    type: "file",
    multiple: false,
    accepts: "documents",
    max_size: 1,
  };
  const field = await admin.api("POST", `/schemas/${id}/fields`, papers);
  const fronts = { key: "fronts", labels: { fr: "Façade" }, type: "file", multiple: true };
  await admin.api("POST", `/schemas/${id}/fields`, { ...fronts, accepts: "images", max_size: 10 });
  const account = await admin.account("Atelier du Port");

  // What it accepts is set in the grid of the field.
  await admin.open(page, `objets/account/tables/accounts.accounts/champs/${field.id}`);
  const grid = gridOf(page);
  await expect(grid.getByRole("heading", { name: "Contrat signé", exact: true })).toBeVisible(SLOW);
  await expect(grid.getByLabel("Ce qu'on accepte")).toHaveValue("documents");
  await grid.getByLabel("Plusieurs fichiers").selectOption({ label: "Oui" });
  await shot(page, "file-field");
  await page.getByRole("button", { name: "Enregistrer", exact: true }).click();
  await expect(grid.getByText("Enregistré")).toBeVisible(SLOW);

  // Images: two at once, the first one is that of the record.
  await admin.open(page, `comptes/${account.id}/modifier`);
  const front = page.getByRole("group", { name: "Façade" });
  const addImage = front.getByLabel("Déposer une image · Façade");
  await expect(addImage).toBeAttached(SLOW);
  await addImage.setInputFiles([
    await image(page, "rue.png", "#2456c7"),
    await image(page, "quai.png", "#c76a24"),
  ]);
  await expect(front.getByRole("button", { name: "Ouvrir quai.png" })).toBeVisible();
  await addImage.setInputFiles(pdf("plan.pdf"));
  await expect(front.getByRole("alert")).toContainText("Ce champ n'accepte que des images.");
  await front.getByRole("button", { name: "Avancer quai.png" }).click();
  await expect(front.getByRole("button", { name: /^Ouvrir/ }).first()).toHaveAccessibleName(
    "Ouvrir quai.png",
  );

  // Documents, dropped there or chosen.
  const paper = page.getByRole("group", { name: "Contrat signé" });
  await expect(paper.getByText("1 Mo au plus par fichier.")).toBeVisible();
  const add = paper.getByLabel("Ajouter un fichier · Contrat signé");
  await add.setInputFiles({ ...pdf("lourd.pdf"), buffer: Buffer.alloc(1_000_001) });
  await expect(paper.getByRole("alert")).toContainText("1 Mo au plus");
  await add.setInputFiles({ ...pdf("faux.pdf"), buffer: Buffer.from("Bonjour") });
  await expect(paper.getByRole("alert")).toContainText("Ce fichier n'est pas un PDF.");
  const dropped = await page.evaluateHandle(() => {
    const all = new DataTransfer();
    all.items.add(new File(["%PDF-1.7\n%%EOF\n"], "Contrat 2026.pdf", { type: "application/pdf" }));
    return all;
  });
  await paper.dispatchEvent("drop", { dataTransfer: dropped });
  await expect(paper.getByRole("button", { name: "Ouvrir Contrat 2026.pdf" })).toBeVisible();
  await shot(page, "file-form");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();

  // On the record: they open there.
  const open = page.getByRole("button", { name: "Ouvrir quai.png" });
  await expect(open.first()).toBeVisible(SLOW);
  await expect(page.locator(".page-title img")).toBeVisible();
  await shot(page, "file-record");
  await open.first().click();
  const dialog = page.getByRole("dialog", { name: "quai.png" });
  await expect(dialog.getByRole("img", { name: "quai.png" })).toBeVisible();
  await shot(page, "file-image");
  const saving = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Télécharger" }).click();
  expect((await saving).suggestedFilename()).toBe("quai.png");
  await dialog.getByRole("button", { name: "Fermer", exact: true }).click();
  await page.getByRole("button", { name: "Ouvrir Contrat 2026.pdf" }).first().click();
  await expect(page.getByRole("dialog").locator("iframe")).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Fermer", exact: true }).click();

  // Taken off, then put back.
  await admin.open(page, `comptes/${account.id}/modifier`);
  await front.getByRole("button", { name: "Retirer quai.png" }).click(SLOW);
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Atelier du Port" })).toBeVisible(SLOW);
  await admin.open(page, `comptes/${account.id}/modifier`);
  await front.getByText("Retirés depuis moins de 30 jours").click(SLOW);
  await shot(page, "file-removed");
  await front.getByRole("button", { name: "Remettre quai.png" }).click();
  await expect(front.getByRole("button", { name: "Ouvrir quai.png" })).toBeVisible();
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Atelier du Port" })).toBeVisible(SLOW);
  await expect(page.getByRole("button", { name: "Ouvrir quai.png" }).first()).toBeVisible();

  // On a phone, nothing goes out of the screen.
  await page.setViewportSize({ width: 390, height: 844 });
  await admin.open(page, `comptes/${account.id}/modifier`);
  await expect(front.getByRole("button", { name: "Ouvrir quai.png" })).toBeVisible(SLOW);
  await shot(page, "file-phone");
  const wide = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(wide).toBeLessThanOrEqual(390);
});
