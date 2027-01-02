import { afterEach, expect, test } from "vitest";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardInformation } from "../../api/types/GuardInformation.ts";
import { load } from "../../i18n/index.ts";
import {
  alike,
  anyOf,
  NOTHING_KNOWN,
  draftOf,
  groupOf,
  isComplete,
  targetOf,
  type Known,
  newField,
  newRelated,
  sentence,
} from "./definition.ts";

afterEach(() => load("fr-FR"));

const information = (
  key: string,
  name: string,
  kind: GuardInformation["kind"],
  more: Partial<GuardInformation> = {},
): GuardInformation => ({
  key,
  labels: { fr: name },
  kind,
  comparisons: ["is", "is_not", "above", "between", "one_of", "filled"],
  list: null,
  choices: [],
  archived: false,
  ...more,
});

const known: Known = {
  types: [
    {
      object: "account",
      is_event: false,
      is_row: false,
      one: { fr: "Compte" },
      many: { fr: "Comptes" },
      read: "accounts.read",
      information: [
        information("name", "Nom", "text"),
        information("status", "Statut", "choice", {
          choices: [{ key: "customer", labels: { fr: "Client", en: "Customer" } }],
        }),
        information("industry", "Secteur", "tree", { list: "accounts.industries" }),
        information("extended.size", "Effectif", "number"),
        information("extended.since", "Depuis", "date"),
        information("extended.vip", "VIP", "boolean"),
      ],
      relations: [
        {
          key: "contacts",
          labels: { fr: "Contacts" },
          one: { fr: "Contact" },
          many: true,
          information: [information("last_name", "Nom de famille", "text")],
        },
        {
          key: "addresses",
          labels: { fr: "Adresses" },
          one: { fr: "Adresse" },
          many: true,
          information: [information("country", "Pays", "country")],
        },
      ],
    },
    {
      object: "contact",
      is_event: false,
      is_row: false,
      one: { fr: "Contact" },
      many: { fr: "Contacts" },
      read: "contacts.read",
      information: [information("last_name", "Nom", "text")],
      relations: [],
    },
  ],
  countries: [
    {
      iso2: "FR",
      iso3: "FRA",
      names: { fr: "France" },
      cultures: [],
      currencies: ["EUR"],
      has_holidays: true,
    },
  ],
  lists: [
    {
      key: "accounts.industries",
      labels: { fr: "Secteurs" },
      tree: true,
      own: false, module: null,
      former: [],
      values: [
        { id: "1", key: "trade", labels: { fr: "Commerce" }, parent_id: null, position: 0, archived_at: null },
        { id: "2", key: "food", labels: { fr: "Restauration" }, parent_id: "1", position: 0, archived_at: null },
      ],
    },
  ],
};

const account = known.types[0]!;

const definition: GuardGroup = {
  matching: "all",
  conditions: [
    { type: "field", field: "status", is: "is", value: "customer" },
    {
      type: "group",
      matching: "any",
      conditions: [
        { type: "field", field: "industry", is: "within", value: "food" },
        { type: "field", field: "extended.size", is: "between", value: [1.5, 1000] },
      ],
    },
    {
      type: "related",
      relation: "contacts",
      quantity: "at_least",
      least: 3,
      matching: "all",
      conditions: [{ type: "field", field: "last_name", is: "filled" }],
    },
  ],
};

test("what is opened and not changed is the same", () => {
  expect(JSON.stringify(groupOf(account, draftOf(definition)))).toBe(
    JSON.stringify(definition),
  );
  expect(isComplete(definition)).toBe(true);
});

test("conditions are told in words", async () => {
  expect(sentence(known, account, definition)).toBe(
    "Statut est Client et (Secteur est dans Commerce › Restauration ou Effectif est entre 1,5 et 1\u202f000) et a au moins 3 : Contacts (Nom de famille est rempli)",
  );
  await load("en-GB", "fr-FR");
  const customer: GuardGroup = { matching: "all", conditions: [definition.conditions[0]!] };
  expect(sentence(known, account, customer)).toBe("Statut is Customer");
});

test("a linked table is told like an object", () => {
  const france: GuardGroup = {
    matching: "all",
    conditions: [{ type: "field", field: "country", is: "is", value: "FR" }],
  };
  const related = { type: "related", relation: "addresses", quantity: "some", ...france } as const;
  expect(sentence(known, account, { matching: "all", conditions: [related] })).toBe(
    "a au moins un : Adresses (Pays est France)",
  );
});

test("whether capital letters matter is kept, only between texts", () => {
  const cased = (field: string, is: "is" | "filled", value?: string): GuardGroup => ({
    matching: "all",
    conditions: [{ type: "field", field, is, ...(value && { value }), case_sensitive: true }],
  });
  const people = targetOf(account, "contacts");
  const name = cased("last_name", "is", "Riou");
  expect(groupOf(people, draftOf(name))).toEqual(name);
  expect(sentence(known, people, name)).toBe(
    "Nom de famille est « Riou » (en respectant les majuscules)",
  );
  const [filled] = groupOf(people, draftOf(cased("last_name", "filled"))).conditions;
  expect(filled).toEqual({ type: "field", field: "last_name", is: "filled" });
});

test("capital letters and accents are asked for separately", () => {
  const people = targetOf(account, "contacts");
  const said = (asked: { case_sensitive?: boolean; accent_sensitive?: boolean }) => {
    const group: GuardGroup = {
      matching: "all",
      conditions: [{ type: "field", field: "last_name", is: "is", value: "Rioù", ...asked }],
    };
    expect(groupOf(people, draftOf(group))).toEqual(group);
    return sentence(known, people, group);
  };
  expect(said({})).toBe("Nom de famille est « Rioù »");
  expect(said({ accent_sensitive: true })).toBe(
    "Nom de famille est « Rioù » (en respectant les accents)",
  );
  expect(said({ case_sensitive: true, accent_sensitive: true })).toBe(
    "Nom de famille est « Rioù » (en respectant les majuscules et les accents)",
  );
});

test("the journal does not know the type of record", () => {
  expect(sentence(known, anyOf(known), definition)).toContain("Statut est Client");
  expect(sentence(NOTHING_KNOWN, anyOf(NOTHING_KNOWN), definition)).toContain("status est customer");
});

test("a value that is missing or means nothing is not sent", () => {
  const start = newField(account);
  const size = { ...start, type: "field", field: "extended.size", other: null, caseSensitive: false, accentSensitive: false } as const;
  const sent = (is: "is" | "between" | "one_of", values: string[]) =>
    groupOf(account, { matching: "all", conditions: [{ ...size, is, values }] });
  expect(sent("is", ["12,5"]).conditions[0]).toMatchObject({ value: 12.5 });
  for (const [is, values] of [
    ["is", []],
    ["is", ["beaucoup"]],
    ["between", ["1", ""]],
    ["one_of", []],
  ] as const) {
    const group = sent(is, [...values]);
    expect(group.conditions[0]).not.toHaveProperty("value");
    expect(isComplete(group)).toBe(false);
  }
});

test("a related object is enough by itself, but not a group", () => {
  const related = newRelated(account);
  const group = groupOf(account, { matching: "all", conditions: [related] });
  expect(group.conditions[0]).toEqual({
    type: "related",
    relation: "contacts",
    quantity: "some",
    matching: "all",
    conditions: [],
  });
  expect(isComplete(group)).toBe(true);
  expect(isComplete({ matching: "all", conditions: [] })).toBe(false);
});

test("only what is alike can be compared", () => {
  const [name, status] = known.types[0]!.information;
  expect(alike(known, "contact", name!).map(({ key }) => key)).toEqual(["last_name"]);
  expect(alike(known, "contact", status!)).toEqual([]);
});
