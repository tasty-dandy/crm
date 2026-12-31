import { expect, nameIt, test } from "./company.ts";

test("a text becomes a reference to an object, pointed at in the diagram", async ({ page, company }) => {
  test.slow();
  const admin = await company.admin();
  const { id } = await admin.account("La filiale");
  await admin.account("La maison mère");
  await admin.open(page, "objets");
  const diagram = page.getByRole("region", { name: "Diagramme de l'objet Compte" });
  const tableOf = (name: string) => diagram.getByRole("group", { name, exact: true });
  const title = (name: string) => diagram.getByRole("button", { name, exact: true });
  const type = page.getByLabel("Type", { exact: true });
  const to = page.getByLabel("Vers", { exact: true });
  const pick = page.getByRole("button", { name: "Choisir dans le diagramme" });
  const save = page.getByRole("button", { name: "Enregistrer", exact: true });
  const asked = page.getByText("Cliquez dans le diagramme sur l'objet vers lequel mène ce champ.");

  // Made as a text, by mistake.
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  await nameIt(page, "Groupe parent", "Parent Group");
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ « Groupe parent » est créé.")).toBeVisible();
  const loops = diagram.locator(".react-flow__edge");
  const before = await loops.count();

  // Its type can change: what it leads to is on the next line.
  await type.selectOption("Lien vers un objet");
  await expect(page.getByLabel("Norme", { exact: true })).toHaveCount(0);
  await save.click();
  await expect(to).toHaveAttribute("aria-invalid", "true");
  await pick.click();
  await expect(asked).toBeVisible();
  await expect(title("Adresses, Table liée")).toHaveAttribute("aria-disabled", "true");
  // Given up with the keyboard, back to where it was asked.
  await page.keyboard.press("Escape");
  await expect(asked).toHaveCount(0);
  await expect(pick).toBeFocused();
  await pick.click();
  // Not an object: nothing happens, and nothing typed is lost.
  await title("Adresses, Table liée").click({ force: true });
  await expect(asked).toBeVisible();
  await title("Contacts, Objet").click();
  await expect(asked).toHaveCount(0);
  await expect(to).toHaveValue("contacts");
  // Any line of the table will do.
  await pick.click();
  await tableOf("Comptes, Objet").getByRole("button", { name: /^Numéro d'entreprise/ }).click();
  await expect(to).toHaveValue("accounts");
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();
  await expect(diagram.getByRole("button", { name: "Groupe parent Compte" })).toBeVisible();
  await expect(loops).toHaveCount(before + 1);

  // Then it is filled with a record, found by its name.
  await page.goto(`/${company.slug}/comptes/${id}/modifier`);
  const box = page.getByRole("group", { name: /^Groupe parent/ });
  await box.getByLabel("Rechercher dans « Comptes »").fill("maison");
  await box.getByRole("button", { name: "La maison mère" }).click();
  await page.locator("main form button[type=submit]").click();
  await expect(page.getByRole("link", { name: "La maison mère" })).toBeVisible();

  // From then on, another type would lose it. The rest can still change.
  await page.goto(`/${company.slug}/objets`);
  await diagram.getByRole("button", { name: "Groupe parent Compte" }).click();
  await expect(page.getByText("Des fiches ont déjà une valeur dans ce champ")).toBeVisible();
  await expect(type).toHaveCount(0);
  await expect(pick).toHaveCount(0);
  await page.getByLabel("Obligatoire", { exact: true }).selectOption("Oui");
  await save.click();
  await expect(page.getByText("Modifications enregistrées.")).toBeVisible();

  // The same from the start, for a new field.
  await title("Contacts, Objet").click();
  await page.getByRole("button", { name: "Ajouter un champ" }).click();
  await nameIt(page, "Parrain", "Referrer");
  await type.selectOption("Lien vers un objet");
  await pick.click();
  await title("Contacts, Objet").click();
  await page.getByRole("button", { name: "Créer le champ" }).click();
  await expect(page.getByText("Le champ « Parrain » est créé.")).toBeVisible();
});
