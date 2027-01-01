import { addProperty, expect, test } from "./company.ts";

test("from prospect to customer", async ({ page, company }) => {
  const admin = await company.admin();
  await addProperty(admin, { key: "size", labels: { fr: "Effectif" }, type: "number", required: true });
  await admin.open(page, "");
  await page.getByRole("link", { name: "Nouveau compte" }).first().click();
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  await expect(page.getByLabel("Responsable")).toHaveValue(admin.id);
  await page.getByLabel("Effectif").fill("douze");
  await page.getByRole("button", { name: "Créer le compte" }).click();
  await expect(page.getByRole("alert")).toContainText("Effectif : Nombre attendu.");
  await expect(page.getByLabel("Effectif")).toBeFocused();
  await page.getByLabel("Effectif").fill("12");
  await page.getByRole("button", { name: "Créer le compte" }).dblclick();

  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
  await expect(page.getByText("Claire Morvan a créé la fiche")).toBeVisible();
  await page.getByRole("button", { name: "Passer en client" }).click();
  await expect(page.getByText("Bravo ! Brasserie du Quai est maintenant votre client.")).toBeVisible();
  await expect(page.getByText("Prospect → Client")).toBeVisible();
  await page.getByRole("button", { name: "Annuler" }).click();
  await expect(page.getByRole("button", { name: "Passer en client" })).toBeVisible();
  await expect(page.getByText("Client → Prospect")).toBeVisible();

  await page.getByRole("link", { name: "Comptes" }).first().click();
  await expect(page.getByText("1 compte", { exact: true })).toBeVisible();
});

test("finding a company", async ({ page, company }) => {
  const admin = await company.admin();
  for (let n = 1; n <= 27; n++) {
    await admin.account(`Compte ${String(n).padStart(2, "0")}`, n === 27 ? { status: "customer" } : {});
  }
  await admin.open(page, "comptes");
  await expect(page.getByText("27 comptes")).toBeVisible();
  await page.getByRole("link", { name: "Suivant" }).click();
  await expect(page.getByText("Page 2 sur 2")).toBeVisible();
  await expect(page.getByRole("link", { name: "Compte 27" })).toBeVisible();

  await page.getByLabel("Rechercher un nom").pressSequentially("compte 1");
  await expect(page.getByText("10 comptes")).toBeVisible();
  await expect(page).toHaveURL(/recherche=compte/);
  await page.reload();
  await expect(page.getByLabel("Rechercher un nom")).toHaveValue("compte 1");
  await page.getByLabel("Statut").selectOption("Client");
  await expect(page.getByText("Aucun compte ne correspond")).toBeVisible();
  await page.goBack();
  await expect(page.getByText("10 comptes")).toBeVisible();
  await page.goForward();
  await page.getByRole("button", { name: "Effacer les filtres" }).click();
  await expect(page.getByText("27 comptes")).toBeVisible();
  await expect(page.getByLabel("Rechercher un nom")).toHaveValue("");
});

test("editing at the same time as someone else", async ({ page, company }) => {
  const admin = await company.admin();
  const paul = await company.member(admin, "Paul Gervais", ["accounts.read", "accounts.write"]);
  const site = await admin.api("POST", "/schemas", { name: "Site" });
  const field = { type: "text", required: true };
  await admin.api("POST", `/schemas/${site.id}/fields`, { ...field, key: "city", labels: { fr: "Ville" } });
  const area = { type: "number", key: "area", labels: { fr: "Surface" } };
  await admin.api("POST", `/schemas/${site.id}/fields`, area);
  await addProperty(admin, {
    key: "sites",
    labels: { fr: "Sites" },
    type: "object",
    multiple: true,
    nested_schema_id: site.id,
  });
  const [bar, hotel, caterer] = [
    (await admin.industry("Bar")).key,
    (await admin.industry("Hôtel")).key,
    (await admin.industry("Traiteur")).key,
  ];
  const account = { name: "Brasserie", status: "prospect", industry: bar };
  const { id } = await admin.account("Brasserie", account);

  await admin.open(page, `comptes/${id}`);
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

  const change = (version: number, industry: string) =>
    paul.api("PUT", `/accounts/${id}`, { version, account: { ...account, industry } });
  await change(1, hotel);
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  const note = page.getByRole("alert");
  await expect(note).toContainText("Paul Gervais a modifié cette fiche pendant que vous écriviez");
  await expect(note).toContainText("Secteur : Bar → Hôtel");
  // And once more in the meantime.
  await change(2, caterer);
  await page.getByRole("button", { name: "Reprendre son changement" }).click();
  await expect(page.getByLabel("Secteur")).toHaveValue(hotel);
  await expect(page.getByLabel("Nom")).toHaveValue("Brasserie du Quai");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(note).toContainText("Secteur : Hôtel → Traiteur");
  await page.getByRole("button", { name: "Reprendre son changement" }).click();
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();

  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
  await expect(page.getByRole("cell", { name: "Nantes" })).toBeVisible();
  await expect(page.locator(".facts").first()).toContainText("Traiteur");
});

test("leaving without saving asks first", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `comptes/${id}/modifier`);
  await page.getByLabel("Nom").fill("Autre");
  await page.getByRole("link", { name: "Annuler" }).click();
  const dialog = page.getByRole("dialog", { name: "Quitter sans enregistrer ?" });
  await dialog.getByRole("button", { name: "Continuer la saisie" }).click();
  await expect(page.getByLabel("Nom")).toHaveValue("Autre");
  await page.getByRole("link", { name: "Annuler" }).click();
  await dialog.getByRole("button", { name: "Quitter sans enregistrer" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie" })).toBeVisible();
});

test("leaving can save first", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `comptes/${id}/modifier`);
  const dialog = page.getByRole("dialog", { name: "Quitter sans enregistrer ?" });
  const leave = async () => {
    await page.getByRole("link", { name: "Contacts", exact: true }).click();
    await dialog.getByRole("button", { name: "Enregistrer et quitter" }).click();
  };

  // Refused: nothing is lost, and one stays where it is told.
  await page.getByLabel("Site web").fill("autre.example");
  await page.getByLabel("Nom").fill(" ");
  await leave();
  await expect(page.getByLabel("Nom")).toHaveAttribute("aria-invalid", "true");
  await expect(page).toHaveURL(new RegExp(`/comptes/${id}/modifier$`));
  await expect(page.getByLabel("Site web")).toHaveValue("autre.example");

  // Saved: on to where one was going, not to the record.
  await page.getByLabel("Nom").fill("Autre");
  await leave();
  await expect(page).toHaveURL(/\/contacts$/);
  await admin.open(page, `comptes/${id}`);
  await expect(page.getByRole("heading", { name: "Autre" })).toBeVisible();
});

test("going back in time, archiving and restoring", async ({ page, company }) => {
  const admin = await company.admin();
  const { key: industry } = await admin.industry("Bar");
  const { id } = await admin.account("Brasserie", { industry });
  const { key: hotel } = await admin.industry("Hôtel");
  const account = { name: "Brasserie", status: "prospect", industry: hotel };
  await admin.api("PUT", `/accounts/${id}`, { version: 1, account });
  await admin.open(page, `comptes/${id}`);

  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Adresse", { exact: true }).fill("3 quai des Brasseurs");
  await dialog.getByLabel("Ville").fill("Nantes");
  // That of the company, unless another one is chosen.
  await expect(dialog.getByLabel("Pays")).toHaveValue("FR");
  await dialog.getByLabel("Pays").selectOption("Suisse");
  await dialog.getByRole("button", { name: "Enregistrer l'adresse" }).click();
  // Its list of countries also holds the one looked for below.
  await expect(dialog).toBeHidden();
  await expect(page.getByText("Facturation, Nantes")).toBeVisible();
  await expect(page.getByText("Suisse", { exact: true })).toBeVisible();
  await expect(page.getByText("Secteur : Bar → Hôtel")).toBeVisible();

  await page.getByRole("link", { name: "Voir la fiche à ce moment" }).last().click();
  await expect(page.getByText("Fiche telle qu'elle était")).toBeVisible();
  await expect(page.locator(".facts").first()).toContainText("Bar");
  await expect(page.getByText("Aucune adresse")).toBeVisible();
  await expect(page.getByRole("link", { name: "Modifier" })).toBeHidden();
  await page.getByRole("link", { name: "Revenir à aujourd'hui" }).click();

  await page.getByRole("button", { name: "Retirer l'adresse" }).click();
  await dialog.getByRole("button", { name: "Retirer l'adresse" }).click();
  await expect(page.getByText("a retiré une adresse")).toBeVisible();

  await page.getByRole("button", { name: "Archiver" }).click();
  await expect(page.getByText("Compte archivé.")).toBeVisible();
  await page.getByRole("button", { name: "Annuler" }).click();
  await page.getByRole("button", { name: "Archiver" }).click();
  await page.getByRole("link", { name: "Comptes" }).first().click();
  await page.getByRole("link", { name: "Voir les comptes archivés" }).click();
  await page.getByRole("link", { name: "Brasserie" }).click();
  await page.getByRole("button", { name: "Restaurer" }).click();
  await expect(page.getByRole("button", { name: "Archiver" })).toBeVisible();
});

test("one address at most is the main one, and it is ticked by hand", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  const first = { kind: "billing", line1: "3 quai des Brasseurs", city: "Nantes", country: "FR" };
  await admin.api("POST", `/accounts/${id}/addresses`, first);
  await admin.open(page, `comptes/${id}`);
  const card = page.locator("section", {
    has: page.getByRole("heading", { name: "Adresses", exact: true }),
  });
  const line = (name: string) => card.getByRole("listitem").filter({ hasText: name });
  const mark = (name: string) => line(name).getByText("Principale", { exact: true });
  const city = page.locator(".facts").first();
  await expect(line("3 quai des Brasseurs")).toBeVisible();
  await expect(mark("3 quai des Brasseurs")).toHaveCount(0);

  // With the keyboard.
  const dialog = page.getByRole("dialog");
  const box = dialog.getByRole("checkbox", { name: "Adresse principale", exact: true });
  const save = dialog.getByRole("button", { name: "Enregistrer l'adresse" });
  await card.getByRole("button", { name: "3 quai des Brasseurs", exact: true }).click();
  await expect(box).not.toBeChecked();
  await expect(box).toHaveAccessibleDescription("Sa ville s'affiche en haut de la fiche.");
  await box.focus();
  await page.keyboard.press("Space");
  await expect(box).toBeChecked();
  await save.click();
  await expect(dialog).toBeHidden();
  await expect(mark("3 quai des Brasseurs")).toBeVisible();
  await expect(page.getByText("Adresse principale : Non → Oui")).toBeVisible();

  // Another one says which one it replaces, and gives its city to the record.
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  await expect(box).not.toBeChecked();
  await expect(box).toHaveAccessibleDescription(
    "Elle prendra la place de « 3 quai des Brasseurs, Nantes ».",
  );
  await dialog.getByLabel("Utilisée pour").selectOption("Livraison");
  await dialog.getByLabel("Adresse", { exact: true }).fill("12 quai des Brumes");
  await dialog.getByLabel("Ville").fill("Brest");
  await box.check();
  if (process.env["SHOTS"]) {
    await box.scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${process.env["SHOTS"]}/fenetre-case.png` });
  }
  await save.click();
  await expect(dialog).toBeHidden();
  await expect(mark("12 quai des Brumes")).toBeVisible();
  await expect(mark("3 quai des Brasseurs")).toHaveCount(0);
  await expect(city).toContainText("Brest");
  await expect(page.getByText("Facturation, Nantes n'est plus l'adresse principale")).toBeVisible();
  if (process.env["SHOTS"]) {
    await page.screenshot({ path: `${process.env["SHOTS"]}/fiche-principale.png`, fullPage: true });
  }

  // As it was: the mark is there, and nothing can be changed.
  await page.getByRole("link", { name: "Voir la fiche à ce moment" }).first().click();
  await expect(page.getByText("Fiche telle qu'elle était")).toBeVisible();
  await expect(mark("3 quai des Brasseurs")).toBeVisible();
  await expect(card.getByRole("button")).toHaveCount(0);
  await page.getByRole("link", { name: "Revenir à aujourd'hui" }).click();

  // Someone who only reads sees the mark, and no way to change it.
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  const his = await page.context().browser()!.newPage();
  await marc.open(his, `comptes/${id}`);
  await expect(his.getByText("Principale", { exact: true })).toBeVisible();
  for (const name of ["Ajouter une adresse", /^12 quai des Brumes$/, /^Retirer l'adresse 12 quai/]) {
    await expect(his.getByRole("button", { name })).toBeDisabled();
  }
  await his.close();

  // Removed, it leaves its place to nobody: the city is again the one of the invoices.
  await page.getByRole("button", { name: "Retirer l'adresse 12 quai des Brumes" }).click();
  await dialog.getByRole("button", { name: "Retirer l'adresse" }).click();
  await expect(line("12 quai des Brumes")).toHaveCount(0);
  await expect(card.getByText("Principale", { exact: true })).toHaveCount(0);
  await expect(city).toContainText("Nantes");

  // Archived, the mark is read and the box is out of reach.
  const [{ id: address }] = (await admin.api<{ addresses: { id: string }[] }>("GET", `/accounts/${id}`))
    .addresses as [{ id: string }];
  await admin.api("PUT", `/accounts/${id}/addresses/${address}`, { ...first, is_primary: true });
  await admin.api("POST", `/accounts/${id}/archive`);
  await page.reload();
  await expect(mark("3 quai des Brasseurs")).toBeVisible();
  await expect(card.getByRole("button")).toHaveCount(0);

  // It is a field like the others, in « Modules ».
  await admin.open(page, "objets/account");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  await expect(
    diagram
      .getByRole("group", { name: "Adresses, Table liée", exact: true })
      .getByRole("button", { name: /^Adresse principale/ }),
  ).toBeVisible();
});

test("a preset can tick the main address, in sight", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie du Port");
  const preset = await admin.api<{ id: string }>("POST", "/presets", {
    target: "accounts.addresses",
    labels: { fr: "Siège" },
    fields: { is_primary: { mode: "constant", value: true } },
  });
  const [profile] = await admin.api<{ id: string }[]>("GET", "/profiles");
  await admin.api("PUT", `/presets/profiles/${profile!.id}`, [
    { preset_id: preset.id, is_default: false },
  ]);
  await admin.open(page, `comptes/${id}`);
  await page.getByRole("button", { name: "Ajouter une adresse" }).click();
  const dialog = page.getByRole("dialog");
  const box = dialog.getByRole("checkbox", { name: "Adresse principale" });
  await expect(box).not.toBeChecked();
  await dialog.getByLabel("Preset").selectOption("Siège");
  await expect(box).toBeChecked();
  await dialog.getByLabel("Preset").selectOption("Aucun preset");
  await expect(box).not.toBeChecked();
});

test("reading only", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie", { website: "javascript:alert(1)" });
  const marc = await company.member(admin, "Marc Delage", ["accounts.read"]);
  await marc.open(page, `comptes/${id}`);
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
  await expect(other.getByRole("heading", { name: "Rapports", exact: true })).toBeVisible();
  await expect(other.getByRole("link", { name: "Comptes" })).toHaveCount(0);
  await other.close();
});

test("a server that does not answer", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `comptes/${id}/modifier`);
  await page.getByLabel("Nom").fill("Autre nom");
  await page.route("**/api/**", (route) => route.abort());
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("alert")).toContainText("Le serveur ne répond pas.");
  await expect(page.getByLabel("Nom")).toHaveValue("Autre nom");
  await page.unroute("**/api/**");
  await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
  await expect(page.getByRole("heading", { name: "Autre nom" })).toBeVisible();

  await page.route("**/api/accounts?**", (route) => route.fulfill({ status: 503 }));
  await page.getByRole("link", { name: "Comptes" }).first().click();
  await expect(page.getByText("Impossible d'afficher cette page")).toBeVisible({ timeout: 10_000 });
  await page.unroute("**/api/accounts?**");
  await page.getByRole("button", { name: "Réessayer" }).click();
  await expect(page.getByRole("link", { name: "Autre nom" })).toBeVisible();
});

for (const [what, held] of [
  ["being saved", "**/api/accounts/*"],
  ["read again once saved", "**/api/accounts/industries"],
] as const) {
  test(`going elsewhere while a record is ${what}`, async ({ page, company }) => {
    const admin = await company.admin();
    const { id } = await admin.account("Brasserie");
    await admin.open(page, `comptes/${id}/modifier`);
    await page.getByLabel("Site web").fill("brasserie.fr");
    let answer = () => {};
    const answered = new Promise<void>((resolve) => (answer = resolve));
    await page.route(held, async (route) => {
      await answered;
      await route.continue();
    });
    const asked = page.waitForRequest(held);
    await page.getByRole("button", { name: "Enregistrer la fiche" }).click();
    await asked;
    await page.getByRole("link", { name: "Contacts" }).click();
    const received = page.waitForResponse(held);
    answer();
    await received;
    await expect(page.getByRole("heading", { name: "Contacts" })).toBeVisible();
    // Not taken back to the record afterwards.
    await page.waitForLoadState("networkidle");
    await expect(page).toHaveURL(/contacts$/);
    expect(await admin.api("GET", `/accounts/${id}`)).toMatchObject({ website: "brasserie.fr" });
  });
}

test("on a phone, nothing goes past the edge", async ({ page, company }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const admin = await company.admin();
  const long = "Établissements-Internationaux-de-Construction-et-de-Rénovation du Grand Ouest";
  await addProperty(admin, {
    key: "origin",
    labels: { fr: "Origine du premier contact commercial" },
    type: "list",
    multiple: true,
    new_list: { labels: { fr: "Origines possibles du premier contact commercial" }, tree: false },
  });
  let parent: string | null = null;
  let industry = "";
  for (const level of [1, 2, 3, 4, 5]) {
    const name = `Construction-et-rénovation de niveau ${level}`;
    ({ id: parent, key: industry } = await admin.industry(name, parent));
  }
  const { id } = await admin.account(long, { industry, website: "https://example.test" });
  const contact = await admin.api("POST", "/contacts", {
    contact: {
      first_name: "Maximilien-Alexandre",
      last_name: long,
    },
    emails: [{ kind: "work", value: `${"adresse-tres-longue".repeat(4)}@example.test` }],
    phones: [{ kind: "landline", value: "+33 (0)1 02 03 04 05" }],
    account: { account_id: id, job_title: "Directeur des opérations internationales" },
  });
  for (const [path, heading] of [
    ["comptes", "Comptes"],
    ["comptes/nouveau", "Nouveau compte"],
    [`comptes/${id}`, long],
    [`comptes/${id}/modifier`, "Modifier le compte"],
    ["contacts", "Contacts"],
    [`contacts/nouveau?compte=${id}`, "Nouveau contact"],
    [`contacts/${contact.id}`, `Maximilien-Alexandre ${long}`],
    [`contacts/${contact.id}/modifier`, "Modifier le contact"],
    ["objets/account/tables/accounts.accounts/nouveau-champ", "Nouveau champ"],
    ["objets", "Modules"],
    ["reglages", "Réglages"],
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

test("what is typed stays while the production gets new settings", async ({ page, company }) => {
  const admin = await company.admin();
  const { id } = await admin.account("Brasserie");
  await admin.open(page, `comptes/${id}/modifier`);
  // As the server answers meanwhile.
  let paused = false;
  await page.route("**/api/auth/access/*", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), updating: paused } });
  });
  await page.route(`**/api/accounts/${id}`, (route) =>
    paused && route.request().method() === "PUT"
      ? route.fulfill({ status: 409, json: { error: { code: "conflict", field: null, reason: "records_paused" } } })
      : route.continue(),
  );
  const save = page.getByRole("button", { name: "Enregistrer la fiche" });
  await page.getByLabel("Nom").fill("Brasserie du Quai");
  paused = true;
  await save.click();
  await expect(page.getByText("ce que vous avez tapé reste ici")).toBeVisible();
  await expect(page.getByText("Saisie en pause.")).toBeVisible();
  await expect(save).toHaveAttribute("aria-disabled", "true");
  paused = false;
  await expect(page.getByText("Saisie en pause.")).toHaveCount(0, { timeout: 10_000 });
  await expect(page.getByLabel("Nom")).toHaveValue("Brasserie du Quai");
  await save.click();
  await expect(page.getByRole("heading", { name: "Brasserie du Quai" })).toBeVisible();
});

test("an account is put under its parent", async ({ page, company }) => {
  const admin = await company.admin();
  const parent = await admin.account("Quai Holding");
  const child = await admin.account("Quai Brasserie");
  await admin.open(page, `comptes/${child.id}/modifier`);
  const box = page.getByRole("group", { name: /^Compte parent/ });
  const save = page.getByRole("button", { name: "Enregistrer la fiche" });

  // Never itself.
  await box.getByLabel("Rechercher dans « Comptes »").fill("quai");
  await expect(box.getByRole("listitem")).toHaveText(["Quai Holding"]);
  await box.getByRole("button", { name: "Quai Holding" }).click();
  await expect(box.getByRole("button", { name: "Changer" })).toBeFocused();
  await save.click();
  const above = page.getByRole("link", { name: "Quai Holding" });
  await expect(above).toBeVisible();
  await above.click();
  await expect(page.getByRole("heading", { name: "Quai Holding" })).toBeVisible();

  // Nor one that is already under it.
  await page.goto(`/${company.slug}/comptes/${parent.id}/modifier`);
  await box.getByRole("button", { name: "Quai Brasserie" }).click();
  await save.click();
  await expect(box.getByText("ni à un compte qui lui est déjà rattaché")).toBeVisible();

  // Read again, then taken away.
  await page.goto(`/${company.slug}/comptes/${child.id}/modifier`);
  await expect(box.getByText("Quai Holding")).toBeVisible();
  await box.getByRole("button", { name: "Changer" }).click();
  await save.click();
  await expect(page.getByRole("heading", { name: "Quai Brasserie" })).toBeVisible();
  await expect(above).toHaveCount(0);
});
