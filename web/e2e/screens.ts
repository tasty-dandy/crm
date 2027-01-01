/** An account page as in the mockup, and what the tests of the screens read there. */
import type { Locator, Page } from "@playwright/test";
import { addProperty, type Company, expect, type Person } from "./company.ts";

export type Json = Record<string, unknown>;

export const information = (key: string) => [{ type: "information", key }];
export const count = [{ type: "calculation", calculation: "count" }];
/** Of the contact in the account that leads to it. */
export const JOB_TITLE = "accounts.link.job_title";
export const words = (text: string) => [{ type: "text", labels: { fr: text } }];

export const placed = (widget: string, path: string[] = [], more: Json = {}) => ({
  type: "widget",
  key: widget,
  widget,
  path,
  ...more,
});
export const supplied = (key: string) => ({ type: "supplied", key });
export const section = (key: string, width: string, content: Json[], arrangement = "top") => ({
  key,
  width,
  arrangement,
  content,
});
export const tab = (key: string, name: string, sections: Json[], more: Json = {}) => ({
  key,
  labels: { fr: name },
  sections,
  ...more,
});

export async function widget(claire: Person, name: string, component: string, object: string, definition: Json) {
  await claire.api("POST", "/widgets", { labels: { fr: name }, component, object, definition });
}

export async function guard(claire: Person, name: string, condition: Json) {
  const definition = { matching: "all", conditions: [condition] };
  await claire.api("POST", "/guards", { labels: { fr: name }, object: "account", definition });
}
export const filled = (field: string) => ({ type: "field", field, is: "filled" });
export const related = (relation: string) => ({
  type: "related",
  relation,
  quantity: "some",
  matching: "all",
  conditions: [],
});

export const layoutOf = (sections: Json[]) => ({ version: null, sections });

/** The page of the mockup, with its widgets, its rail and its tabs. */
export async function arrange(claire: Person) {
  const property = (key: string, name: string, type: string, more: Json = {}) =>
    addProperty(claire, { key, labels: { fr: name }, type, multiple: false, ...more });
  await property("contract", "Numéro de contrat", "text");
  await property("payment", "Délai de paiement", "text");
  await property("origin", "Origine", "text");
  await property("size", "Effectif", "number");
  await property("since", "Client depuis", "date");
  await property("bank", "IBAN", "text");
  const contacts = await claire.api("PUT", "/schemas/tables/contacts");
  await claire.api("POST", `/schemas/${contacts.id}/fields`, {
    key: "arrival",
    labels: { fr: "Arrivée" },
    type: "date",
    multiple: false,
  });

  await guard(claire, "Identité vérifiée", filled("registration_number"));
  await guard(claire, "Contact principal", related("contacts"));
  await guard(claire, "Conditions acceptées", filled("extended.payment"));
  await guard(claire, "Compte bancaire", filled("extended.bank"));
  await guard(claire, "Premier devis", filled("website"));

  const step = (key: string, name: string) => ({ key, labels: { fr: name }, guard: key });
  await widget(claire, "Ouverture du compte", "rail", "account", {
    steps: {
      type: "guards",
      steps: [
        step("identite_verifiee", "Identité vérifiée"),
        step("contact_principal", "Contact principal"),
        step("conditions_acceptees", "Conditions acceptées"),
        step("compte_bancaire", "Compte bancaire"),
        step("premier_devis", "Premier devis"),
      ],
    },
  });
  await widget(claire, "Contacts", "number", "contact", {
    places: { value: count, detail: words("personnes") },
  });
  await widget(claire, "Effectif", "number", "account", {
    places: { value: information("extended.size"), detail: words("salariés") },
  });
  await widget(claire, "Client depuis", "number", "account", {
    places: { value: information("extended.since") },
  });
  await widget(claire, "Conditions commerciales", "details", "account", {
    places: {
      information: ["contract", "payment", "origin"].flatMap((key) => information(`extended.${key}`)),
    },
  });
  await widget(claire, "Liste des contacts", "list", "contact", {
    places: {
      title: information("record.name"),
      subtitle: information(JOB_TITLE),
      right: information("emails.value"),
    },
    opens: true,
  });
  await widget(claire, "Contacts par fonction", "bars", "contact", {
    places: { group: information(JOB_TITLE), value: count },
  });
  await widget(claire, "Comptes rattachés", "table", "account", {
    places: { columns: ["name", "addresses.city", "status"].flatMap(information) },
    opens: true,
  });
  await widget(claire, "Arrivée des contacts", "timeline", "contact", {
    places: {
      date: information("extended.arrival"),
      title: information("record.name"),
      detail: information(JOB_TITLE),
    },
  });

  const people = ["contacts"];
  const sections = [
    section("steps", "full", [
      placed("ouverture_du_compte", [], {
        tabs: { contact_principal: "general", identite_verifiee: "history", conditions_acceptees: "group" },
      }),
    ]),
    section(
      "figures",
      "full",
      [placed("contacts", people), placed("effectif"), placed("client_depuis")],
      "left",
    ),
    {
      key: "tabs",
      width: "full",
      arrangement: "tabs",
      tabs: [
        tab("general", "Général", [
          section("wide", "two_thirds", [
            placed("conditions_commerciales"),
            placed("liste_des_contacts", people),
          ]),
          section("narrow", "third", [
            placed("contacts_par_fonction", people),
            supplied("accounts.addresses"),
          ]),
        ]),
        tab("group", "Groupe", [
          section("accounts", "full", [
            placed("comptes_rattaches", ["children"], { hide_when_empty: true }),
          ]),
        ]),
        tab("history", "Historique", [
          section("arrivals", "half", [placed("arrivee_des_contacts", people)]),
          section("changes", "half", [supplied("accounts.history")]),
        ]),
      ],
    },
  ];
  await claire.api("PUT", "/widgets/screens/account/layout", layoutOf(sections));
}

export const yearsAgo = (years: number) => `${new Date().getFullYear() - years}-01-01`;

/** An account in the middle of its steps, with its contacts. */
export async function brewery(claire: Person) {
  const quai = await claire.account("Brasserie du Quai", {
    status: "customer",
    registration_number: "123 456 782",
    extended: { contract: "CT-2023-0418", origin: "Salon", size: 12, since: yearsAgo(3) },
  });
  for (const [first_name, last_name, job_title, arrival] of [
    ["Louise", "Bertin", "Gérante", "2022-02-01"],
    ["Hugo", "Denis", "Comptable", "2023-09-04"],
    ["Léa", "Martin", "Cuisine", "2024-01-15"],
    ["Sami", "Roche", "Cuisine", "2024-03-12"],
  ]) {
    const contact = await claire.api("POST", "/contacts", {
      contact: { first_name, last_name, extended: { arrival } },
      account: { account_id: quai.id, job_title },
    });
    const value = `${first_name!.toLowerCase().replace("é", "e")}@quai.example`;
    await claire.api("POST", `/contacts/${contact.id}/emails`, { kind: "work", value });
  }
  return quai;
}

export const card = (page: Page, name: string) =>
  page.locator(".widget").filter({ has: page.getByRole("heading", { name, exact: true }) });
export const tabs = (page: Page) => page.getByRole("navigation", { name: "Onglets" });

// On a slow computer, a page full of widgets is long to come.
export const SLOW = { timeout: 30_000 };

/** Waits for the page and all that its widgets show. */
export async function loaded(page: Page) {
  await expect(page.locator(".arranged").first()).toBeVisible(SLOW);
  await expect(page.getByText("Chargement…")).toHaveCount(0, SLOW);
}

export const press = (within: Page | Locator, name: string) =>
  within.getByRole("button", { name, exact: true }).click();
export const grid = (page: Page) => page.locator(".pg");
export const line = (page: Page, name: string) => grid(page).getByLabel(name, { exact: true });
export const subject = (page: Page) => grid(page).locator(".pg-title");
/** Its settings show in the grid. */
export const set = (page: Page, name: string) =>
  press(page.locator(".arrange"), `Régler « ${name} »`);
export const grip = (page: Page, name: string) =>
  page.locator(".arrange").getByRole("button", { name: `Déplacer « ${name} »` });
export const relation = (page: Page, name: string | RegExp) =>
  page.getByRole("treeitem", { name });

export async function customize(page: Page) {
  await page.getByRole("link", { name: "Personnaliser la fiche" }).click(SLOW);
  await expect(page.locator(".arrange-bar")).toBeVisible(SLOW);
  await expect(page.locator(".arrange").getByText("Chargement…")).toHaveCount(0, SLOW);
}

export async function save(page: Page) {
  await press(page.locator(".arrange-bar"), "Enregistrer");
}

/** Back on the page itself. */
export async function saved(page: Page) {
  await save(page);
  await expect(page.locator(".arrange-bar")).toHaveCount(0, SLOW);
  await loaded(page);
}

export async function people(claire: Person, account: string, names: [string, string, string][]) {
  for (const [first_name, last_name, job_title] of names) {
    await claire.api("POST", "/contacts", {
      contact: { first_name, last_name },
      account: { account_id: account, job_title },
    });
  }
}

export async function lay(claire: Person, sections: Json[]) {
  const path = "/widgets/screens/account/layout";
  const { version } = await claire.api<{ version: string | null }>("GET", path);
  await claire.api("PUT", path, { version, sections });
}

/** A list of contacts, alone in a section, on the page of an account with two contacts. */
export async function simple(company: Company, page: Page) {
  const claire = await company.admin();
  const quai = await claire.account("Brasserie du Quai", { status: "customer" });
  await people(claire, quai.id, [
    ["Hugo", "Denis", "Comptable"],
    ["Nora", "Petit", "Gérante"],
  ]);
  const definition = { places: { title: information("record.name") } };
  await widget(claire, "Équipe", "list", "contact", definition);
  await lay(claire, [
    { ...section("main", "full", [placed("equipe", ["contacts"])]), labels: { fr: "Principale" } },
  ]);
  await claire.open(page, `comptes/${quai.id}`);
  await loaded(page);
  return { claire, quai };
}
