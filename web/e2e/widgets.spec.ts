import { expect, test } from "./company.ts";
import {
  arrange,
  brewery,
  card,
  count,
  layoutOf,
  loaded,
  placed,
  section,
  supplied,
  tab,
  tabs,
  widget,
} from "./screens.ts";

test("la fiche suit le rangement de l'entreprise", async ({ company, page }) => {
  const claire = await company.admin();
  await arrange(claire);
  const quai = await brewery(claire);
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);

  const rail = page.getByRole("list", { name: "Ouverture du compte" });
  await expect(rail.getByRole("listitem")).toHaveText([
    /1 Identité vérifiée\(fait\)/,
    /2 Contact principal\(fait\)/,
    /3 Conditions acceptées\(à faire maintenant\)/,
    /4 Compte bancaire\(pas encore\)/,
    /5 Premier devis\(pas encore\)/,
  ]);
  await expect(rail.locator('[aria-current="step"]')).toContainText("Conditions acceptées");
  await expect(card(page, "Ouverture du compte")).toContainText("2 étapes sur 5 traitées");

  await expect(card(page, "Contacts")).toContainText("4 personnes");
  await expect(card(page, "Effectif")).toContainText("12 salariés");
  await expect(card(page, "Client depuis")).toContainText("3 ans");
  const facts = card(page, "Conditions commerciales");
  await expect(facts).toContainText("CT-2023-0418");
  await expect(facts.getByText("Non renseigné")).toHaveCount(1);
  const people = card(page, "Liste des contacts").getByRole("listitem");
  await expect(people.first()).toContainText("Hugo Denis");
  await expect(people.first()).toContainText("Comptable");
  await expect(people.first()).toContainText("hugo@quai.example");
  await expect(card(page, "Contacts par fonction").getByRole("listitem")).toHaveText([
    "Cuisine2",
    "Comptable1",
    "Gérante1",
  ]);

  // No account in its group: no tab, and the step that opens it leads nowhere.
  await expect(tabs(page).getByRole("link")).toHaveText(["Général", "Historique"]);
  await expect(rail.getByRole("button")).toHaveCount(2);

  // A step opens its tab, whose address can be sent.
  await rail.getByRole("button", { name: "Identité vérifiée" }).click();
  await expect(tabs(page).getByRole("link", { name: "Historique" })).toBeFocused();
  await expect(card(page, "Arrivée des contacts").getByRole("listitem").first()).toHaveText(
    "12 mars 2024Sami Roche · Cuisine",
  );
  await expect(page.getByRole("heading", { name: "Historique" })).toBeVisible();
  await expect(card(page, "Conditions commerciales")).toBeHidden();
  await expect(page).toHaveURL(/\?onglet=history$/);
  await page.reload();
  await loaded(page);
  await expect(card(page, "Arrivée des contacts")).toBeVisible();
  await page.goBack();
  await expect(card(page, "Conditions commerciales")).toBeVisible();

  // The page follows what is done in it, and a widget opens its records.
  await claire.account("Brasserie du Port", { status: "customer", parent_id: quai.id });
  await page.goto(`${page.url().split("?")[0]}?onglet=group`);
  await loaded(page);
  const group = card(page, "Comptes du groupe");
  await expect(group.getByRole("row")).toHaveText(["NomAdresses – VilleStatut", /Brasserie du Port.*Client/]);
  await group.getByRole("link", { name: "Brasserie du Port" }).click();
  await expect(page.getByRole("heading", { name: "Brasserie du Port" })).toBeVisible();
  await expect(card(page, "Contacts")).toContainText("0 personnes");
  await expect(card(page, "Liste des contacts")).toContainText("Rien à afficher.");
  // Hidden here: the first one instead, whatever the address says.
  await page.goto(`${page.url()}?onglet=group`);
  await loaded(page);
  await expect(card(page, "Conditions commerciales")).toBeVisible();
});

test("un widget en panne n'arrête pas les autres", async ({ company, page }) => {
  const claire = await company.admin();
  await arrange(claire);
  const quai = await brewery(claire);
  let broken = true;
  await page.route("**/data/contacts_par_fonction?*", (route) =>
    broken ? route.fulfill({ status: 403, json: { error: { code: "forbidden" } } }) : route.continue(),
  );
  const read: string[] = [];
  page.on("request", (request) => read.push(request.url()));
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  const bars = card(page, "Contacts par fonction");
  await expect(bars.getByRole("alert")).toContainText("Ce widget n'a pas pu s'afficher.");
  await expect(card(page, "Liste des contacts")).toContainText("Louise Bertin");
  broken = false;
  await bars.getByRole("button", { name: "Réessayer" }).click();
  await expect(bars.getByRole("listitem")).toHaveCount(3);
  // Nothing is read for a closed tab.
  expect(read.filter((url) => url.includes("/data/arrivee_des_contacts"))).toEqual([]);
});

test("sans le droit de voir les contacts, rien n'en parle", async ({ browser, company, page, baseURL }) => {
  const claire = await company.admin();
  await arrange(claire);
  const quai = await brewery(claire);
  const paul = await company.member(claire, "Paul Vidal", ["accounts.read"]);
  await paul.open(page, `comptes/${quai.id}`);
  await loaded(page);
  await expect(card(page, "Effectif")).toContainText("12");
  const main = page.getByRole("main");
  await expect(main.locator(".widget h2")).toHaveText([
    "Ouverture du compte",
    "Effectif",
    "Client depuis",
    "Conditions commerciales",
  ]);
  await expect(main).not.toContainText("Louise");
  await expect(tabs(page).getByRole("link")).toHaveText(["Général", "Historique"]);

  // On a telephone, the same in the same order, in a single column.
  const small = await browser.newContext({
    ...(baseURL ? { baseURL } : {}),
    viewport: { width: 390, height: 800 },
  });
  const phone = await small.newPage();
  await claire.open(phone, `comptes/${quai.id}`);
  await loaded(phone);
  await expect(card(phone, "Contacts par fonction").getByRole("listitem")).toHaveCount(3);
  await expect(phone.locator(".widget h2")).toHaveText([
    "Ouverture du compte",
    "Contacts",
    "Effectif",
    "Client depuis",
    "Conditions commerciales",
    "Liste des contacts",
    "Contacts par fonction",
  ]);
  const lefts = await phone
    .locator(".widget, .path.rail li")
    .evaluateAll((all) => all.map((one) => Math.round(one.getBoundingClientRect().width)));
  // The cards are as wide as each other, and so are the steps in theirs.
  expect(new Set(lefts).size).toBe(2);
  expect(await phone.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  await small.close();
});

test("une entreprise qui n'a rien rangé garde la même fiche", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai");
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  await expect(page.locator(".width-two_thirds h2")).toHaveText([
    "Contacts",
    "Propriétés de Norélia",
    "Adresses",
    "Responsable",
  ]);
  const history = page.locator(".width-third");
  await expect(history.getByRole("heading")).toHaveText("Historique");
  const [wide, narrow] = await Promise.all([
    page.locator(".width-two_thirds").boundingBox(),
    history.boundingBox(),
  ]);
  expect(narrow!.y).toBe(wide!.y);
  expect(Math.abs(wide!.width / narrow!.width - 2)).toBeLessThan(0.1);
});

test("beaucoup de chiffres vont à la ligne, sans défilement", async ({ company, page }) => {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai");
  await widget(claire, "Contacts", "number", "contact", { places: { value: count } });
  const many = Array.from({ length: 12 }, (_, i) => placed("contacts", ["contacts"], { key: `n${i}` }));
  const inner = { ...section("inner", "full", many, "left"), type: "section" };
  const nested = {
    key: "tabs",
    width: "full",
    arrangement: "tabs",
    tabs: [
      tab("first", "Un", [section("a", "full", [supplied("accounts.owner")])]),
      tab("second", "Deux", [
        {
          key: "within",
          width: "full",
          arrangement: "tabs",
          tabs: [
            tab("third", "Trois", [section("b", "full", [supplied("accounts.addresses")])]),
            tab("fourth", "Quatre", [section("c", "full", [inner])]),
          ],
        },
      ]),
    ],
  };
  await claire.api("PUT", "/widgets/screens/account/layout", layoutOf([nested]));
  // A tab in another one opens both.
  await claire.open(page, `comptes/${quai.id}?onglet=fourth`);
  await loaded(page);
  const cards = page.locator(".widget");
  await expect(cards).toHaveCount(12);
  const tops = await cards.evaluateAll((all) => all.map((one) => one.getBoundingClientRect().top));
  expect(new Set(tops).size).toBeGreaterThan(1);
  const { scrolled, seen } = await page.evaluate(() => ({
    scrolled: document.documentElement.scrollWidth,
    seen: document.documentElement.clientWidth,
  }));
  expect(scrolled).toBe(seen);
  await tabs(page).getByRole("link", { name: "Trois" }).click();
  await expect(page.getByRole("heading", { name: "Adresses" })).toBeVisible();
  await expect(page).toHaveURL(/\?onglet=second&onglet=third$/);
});
