import { expect, test } from "vitest";
import { settingAddresses } from "./settingAddresses.ts";

const table = (key: string, kind: string, object: string, target: string | null = null) => ({
  key,
  kind,
  object,
  target,
  block: "base",
});
const field = (id: string, more = {}) => ({ id, list: null, nested_schema_id: null, ...more });
const KNOWN = {
  structure: {
    blocks: [],
    tables: [
      table("accounts.accounts", "object", "account", "accounts"),
      table("accounts.address_types", "list", "address_type"),
      table("contacts.contacts", "object", "contact", "contacts"),
      table("contacts.account_links", "relation", "contact", "contacts.account_links"),
      table("m_sales.deal", "object", "m_sales:deal", "m_sales.deal"),
      table("m_sales.deal__lines", "part", "m_sales:deal", "m_sales.deal__lines"),
    ],
    links: [{ key: "contacts.account_links", from: "contacts.contacts", to: "accounts.accounts" }],
  },
  schemas: [
    { id: "deals", target: "m_sales.deal", fields: [field("amount"), field("g", { nested_schema_id: "group" })] },
    { id: "group", target: null, fields: [field("inside", { list: "origins" })] },
    { id: "jobs", target: "contacts.account_links", fields: [field("since")] },
    { id: "sent", target: "m_sales.event:won", fields: [field("total")] },
    { id: "alone", target: null, fields: [field("lost")] },
  ],
  tables: [{ module: "sales", object: "m_sales.deal", key: "lines", table: "m_sales.deal__lines" }],
  lists: [{ key: "origins", own: true }],
  modules: [{ key: "sales" }],
  objects: [{ id: "1", module: "sales", key: "deal" }],
  events: [{ id: "won", module: "sales", key: "won", schema_id: "sent" }],
} as unknown as Parameters<typeof settingAddresses>[0];

const at = (setting: string, place: Record<string, string>, owner: string | null = null) =>
  settingAddresses(KNOWN)[setting]!(place, owner && { id: owner });
const DEAL = "objets/m_sales%3Adeal";

test("a property leads to its place in the table that shows it", () => {
  expect(at("schema", { id: "amount" }, "deals")).toBe(`${DEAL}/tables/m_sales.deal/champs/amount`);
  // In a group, and in what a link holds.
  expect(at("schema", { id: "inside" }, "group")).toBe(`${DEAL}/tables/m_sales.deal/champs/inside`);
  expect(at("schema", { id: "since" }, "jobs")).toBe(
    "objets/contact/tables/contacts.contacts/champs/since",
  );
  expect(at("schema", { id: "total" }, "sent")).toBe("objets/evenements/tables/won/champs/total");
  // Their order leads to all of them.
  expect(at("schema", {}, "deals")).toBe(`${DEAL}/tables/m_sales.deal`);
  // No table has it.
  expect(at("schema", { id: "lost" }, "alone")).toBeUndefined();
});

test("the other settings of « Modules » lead to their page", () => {
  expect(at("module", { key: "sales" })).toBe("objets/nos-modules/sales");
  expect(at("object", { module: "sales", key: "deal" })).toBe(DEAL);
  expect(at("linked_table", { module: "sales", object: "m_sales.deal", key: "lines" })).toBe(
    `${DEAL}/tables/m_sales.deal__lines`,
  );
  expect(at("reference_record", { id: "r", object_id: "1" })).toBe(`${DEAL}/donnees/r`);
  expect(at("norm", { key: "siret" })).toBe("objets/account/normes/siret");
  expect(at("personal_field", { table_name: "accounts.accounts", key: "industry" })).toBe(
    "objets/account/tables/accounts.accounts/champs/industry",
  );
  expect(at("searchable_field", { table_name: "accounts.accounts", key: "industry" })).toBe(
    "objets/account/tables/accounts.accounts/champs/industry",
  );
  // Of what a link holds: drawn in the table that it starts from.
  expect(at("personal_field", { table_name: "contacts.account_links", key: "job_title" })).toBe(
    "objets/contact/tables/contacts.contacts/champs/job_title",
  );
  expect(at("list", { key: "origins" })).toBe("objets/account/tables/origins");
  expect(at("list_value", { list: "origins", id: "v" })).toBe(
    "objets/account/tables/origins/valeurs/v",
  );
});

test("what is archived leads nowhere", () => {
  expect(at("module", { key: "gone" })).toBeUndefined();
  expect(at("object", { module: "gone", key: "deal" })).toBeUndefined();
  expect(at("list", { key: "gone" })).toBeUndefined();
});
