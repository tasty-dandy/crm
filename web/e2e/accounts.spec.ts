import { addProperty, expect, test } from "./company.ts";

test("from prospect to customer", async ({ page, company }) => {
  const admin = await company.admin();
  await addProperty(admin, { key: "size", label: "Effectif", type: "number", required: true });
  await admin.open(page, "");
  await page.getByRole("link", { name: "Nouvelle société" }).first().click();
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  await expect(page.getByLabel("Responsable")).toHaveValue(admin.id);
  await page.getByLabel("Effectif").fill("douze");
  await page.getByRole("button", { name: "Créer la société" }).click();
  await expect(page.getByRole("alert")).toContainText("Effectif : Nombre attendu.");
  await expect(page.getByLabel("Effectif")).toBeFocused();
  await page.getByLabel("Effectif").fill("12");
  await page.getByRole("button", { name: "Créer la société" }).dblclick();

  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
  await expect(page.getByText("Claire Morvan a créé la fiche")).toBeVisible();
  await page.getByRole("button", { name: "Passer en client" }).click();
  await expect(page.getByText("Bravo ! Brasserie du Quai est maintenant votre client.")).toBeVisible();
  await expect(page.getByText("Prospect → Client")).toBeVisible();
  await page.getByRole("button", { name: "Annuler" }).click();
  await expect(page.getByRole("button", { name: "Passer en client" })).toBeVisible();
  await expect(page.getByText("Client → Prospect")).toBeVisible();

  await page.getByRole("link", { name: "Sociétés" }).first().click();
  await expect(page.getByText("1 société", { exact: true })).toBeVisible();
});

test("finding a company", async ({ page, company }) => {
  const admin = await company.admin();
  for (let n = 1; n <= 27; n++) {
    await admin.account(`Société ${String(n).padStart(2, "0")}`, n === 27 ? { status: "customer" } : {});
  }
  await admin.open(page, "societes");
  await expect(page.getByText("27 sociétés")).toBeVisible();
  await page.getByRole("link", { name: "Suivant" }).click();
  await expect(page.getByText("Page 2 sur 2")).toBeVisible();
  await expect(page.getByRole("link", { name: "Société 27" })).toBeVisible();

  await page.getByLabel("Rechercher un nom").pressSequentially("société 1");
  await expect(page.getByText("10 sociétés")).toBeVisible();
  await expect(page).toHaveURL(/recherche=soci/);
  await page.reload();
  await expect(page.getByLabel("Rechercher un nom")).toHaveValue("société 1");
  await page.getByLabel("Statut").selectOption("Client");
  await expect(page.getByText("Aucune société ne correspond")).toBeVisible();
  await page.goBack();
  await expect(page.getByText("10 sociétés")).toBeVisible();
  await page.goForward();
  await page.getByRole("button", { name: "Effacer les filtres" }).click();
  await expect(page.getByText("27 sociétés")).toBeVisible();
  await expect(page.getByLabel("Rechercher un nom")).toHaveValue("");
});

test("editing at the same time as someone else", async ({ page, company }) => {
  const admin = await company.admin();
  const paul = await company.member(admin, "Paul Gervais", ["accounts.read", "accounts.write"]);
  const site = await admin.api("POST", "/schemas", { name: "Site" });
  const field = { type: "text", required: true };
  await admin.api("POST", `/schemas/${site.id}/fields`, { ...field, key: "city", label: "Ville" });
  const area = { type: "number", key: "area", label: "Surface" };
  await admin.api("POST", `/schemas/${site.id}/fields`, area);
  await addProperty(admin, {
    key: "sites",
    label: "Sites",
    type: "object",
    multiple: true,
    nested_schema_id: site.id,
  });
  const account = { name: "Brasserie", status: "prospect", phone: "01" };
  const { id } = await admin.account("Brasserie", account);

  await admin.open(page, `societes/${id}`);
  await page.getByRole("link", { name: "Modifier" }).click();
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  await page.getByRole("button", { name: "Ajouter : Sites" }).click();
  await page.getByRole("button", { name: "Ajouter : Sites" }).click();
  await page.getByLabel("Ville").first().fill("Nantes");
  await page.getByLabel("Ville").nth(1).fill("Angers");
  await page.getByLabel("Surface").nth(1).fill("grande");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByLabel("Surface").nth(1)).toBeFocused();
  await page.getByRole("button", { name: "Retirer Sites 2" }).click();

  const change = (version: number, phone: string) =>
    paul.api("PUT", `/accounts/${id}`, { version, account: { ...account, phone } });
  await change(1, "02");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  const note = page.getByRole("alert");
  await expect(note).toContainText("Paul Gervais a modifié cette fiche pendant que vous écriviez");
  await expect(note).toContainText("Téléphone : 01 → 02");
  // And once more in the meantime.
  await change(2, "03");
  await page.getByRole("button", { name: "Reprendre son changement" }).click();
  await expect(page.getByLabel("Téléphone")).toHaveValue("02");
  await expect(page.getByLabel("Nom")).toHaveValue("Brasserie du Quai");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(note).toContainText("Téléphone : 02 → 03");
  await page.getByRole("button", { name: "Reprendre son changement" }).click();
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();

  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
  await expect(page.getByRole("cell", { name: "Nantes" })).toBeVisible();
  await expect(page.locator(".facts").first()).toContainText("03");
});

test("leaving without saving asks first", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `societes/${id}/modifier`);
  await page.getByLabel("Nom").fill("Autre");
  await page.getByRole("link", { name: "Annuler" }).click();
  const dialog = page.getByRole("dialog", { name: "Quitter sans enregistrer ?" });
  await dialog.getByRole("button", { name: "Continuer la saisie" }).click();
  await expect(page.getByLabel("Nom")).toHaveValue("Autre");
  await page.getByRole("link", { name: "Annuler" }).click();
  await dialog.getByRole("button", { name: "Quitter sans enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie" })).toBeVisible();
});

test("going back in time, archiving and restoring", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie", { phone: "01" });
  const account = { name: "Brasserie", status: "prospect", phone: "02" };
  await admin.api("PUT", `/accounts/${id}`, { version: 1, account });
  await admin.open(page, `societes/${id}`);

  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Adresse", { exact: true }).fill("3 quai des Brasseurs");
  await dialog.getByLabel("Ville").fill("Nantes");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  await expect(page.getByText("Facturation, Nantes")).toBeVisible();
  await expect(page.getByText("Téléphone : 01 → 02")).toBeVisible();

  await page.getByRole("link", { name: "Voir la fiche à ce moment" }).last().click();
  await expect(page.getByText("Fiche telle qu'elle était")).toBeVisible();
  await expect(page.locator(".facts").first()).toContainText("01");
  await expect(page.getByText("Aucune adresse.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Modifier" })).toBeHidden();
  await page.getByRole("link", { name: "Revenir à aujourd'hui" }).click();

  await page.getByRole("button", { name: "Retirer l'adresse" }).click();
  await dialog.getByRole("button", { name: "Retirer l'adresse" }).click();
  await expect(page.getByText("a retiré une adresse")).toBeVisible();

  await page.getByRole("button", { name: "Archiver" }).click();
  await expect(page.getByText("Société archivée.")).toBeVisible();
  await page.getByRole("button", { name: "Annuler" }).click();
  await page.getByRole("button", { name: "Archiver" }).click();
  await page.getByRole("link", { name: "Sociétés" }).first().click();
  await page.getByRole("link", { name: "Voir les sociétés archivées" }).click();
  await page.getByRole("link", { name: "Brasserie" }).click();
  await page.getByRole("button", { name: "Restaurer" }).click();
  await expect(page.getByRole("button", { name: "Archiver" })).toBeVisible();
});

test("reading only", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie", { website: "javascript:alert(1)" });
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  await marc.open(page, `societes/${id}`);
  await expect(page.getByText("Lecture seule.")).toContainText("Lecture seule.");
  for (const name of ["Archiver", "Modifier", "Passer en client", "Ajouter une adresse"]) {
    await expect(page.getByRole("button", { name })).toBeDisabled();
  }
  await page.getByRole("button", { name: "Passer en client" }).click({ force: true });
  await expect(page.getByText("Bravo")).toBeHidden();
  // Only real web addresses are links.
  await expect(page.getByText("javascript:alert(1)")).toBeVisible();
  await expect(page.getByRole("link", { name: "javascript:alert(1)" })).toHaveCount(0);

  const nobody = await company.member(admin, "Zoé Petit", []);
  const other = await page.context().browser()!.newPage();
  await nobody.open(other, "");
  await expect(other.getByRole("heading", { name: "Propriétés des sociétés" })).toBeVisible();
  await expect(other.getByRole("link", { name: "Sociétés" })).toHaveCount(0);
  await other.close();
});

test("a server that does not answer", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `societes/${id}/modifier`);
  await page.getByLabel("Nom").fill("Autre nom");
  await page.route("**/api/**", (route) => route.abort());
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("alert")).toContainText("Le serveur ne répond pas.");
  await expect(page.getByLabel("Nom")).toHaveValue("Autre nom");
  await page.unroute("**/api/**");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Autre nom" })).toBeVisible();

  await page.route("**/api/accounts?**", (route) => route.fulfill({ status: 503 }));
  await page.getByRole("link", { name: "Sociétés" }).first().click();
  await expect(page.getByText("Impossible d'afficher cette page")).toBeVisible({ timeout: 10_000 });
  await page.unroute("**/api/accounts?**");
  await page.getByRole("button", { name: "Réessayer" }).click();
  await expect(page.getByRole("link", { name: "Autre nom" })).toBeVisible();
});

test("on a phone, nothing goes past the edge", async ({ page, company }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const admin = await company.admin();
  const long = "Établissements-Internationaux-de-Construction-et-de-Rénovation du Grand Ouest";
  await addProperty(admin, {
    key: "origin",
    label: "Origine du premier contact commercial",
    type: "choice",
    options: ["Salon professionnel", "Recommandation d'un client existant"],
  });
  const { id } = await admin.account(long, { industry: "Bâtiment", website: "https://example.test" });
  for (const [path, heading] of [
    ["societes", "Sociétés"],
    ["societes/nouvelle", "Nouvelle société"],
    [`societes/${id}`, long],
    [`societes/${id}/modifier`, "Modifier la société"],
    ["proprietes", "Propriétés des sociétés"],
  ] as const) {
    await admin.open(page, path);
    await expect(page.getByRole("heading", { name: heading, exact: true })).toBeVisible();
    await page.waitForLoadState("networkidle");
    const { scroll, width } = await page.evaluate(() => ({
      scroll: document.documentElement.scrollWidth,
      width: window.innerWidth,
    }));
    expect(scroll, path).toBeLessThanOrEqual(width);
  }
});
