import { afterEach, expect, test } from "vitest";
import type { Field } from "../../../api/types/Field.ts";
import type { ExtendedSchema } from "../schema.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { load } from "../../../i18n/index.ts";
import {
  addedField,
  countOf,
  diagramOf,
  hostOf,
  specializationsIn,
  linkName,
  listsLeftBy,
  listUsers,
  nativeFields,
  normUsers,
  objectOf,
  scopeFor,
  scopeOf,
  selectionOf,
  tableOf,
  withTargets,
} from "./model.ts";

afterEach(() => load("fr-FR"));

const names = (fr: string, de = fr) => ({ fr, en: fr, es: fr, de, it: fr });
const text = (key: string, name: string) => ({
  key,
  names: names(name),
  kind: "text" as const,
  required: true,
  target: null,
});
const table = (
  key: string,
  kind: StructureTable["kind"],
  object: string,
  name: string,
): StructureTable => ({
  key,
  kind,
  object,
  block: "base",
  names: names(name),
  one: names(name.replace(/s$/, "")),
  read: `${key.split(".")[0]}.read`,
  target: kind === "object" ? key.split(".")[0]! : null,
  values: null,
  fields: [text("name", "Nom")],
});
const link = (key: string, from: string, to: string, field: string | null = null) => ({
  key,
  kind: field ? ("column" as const) : ("relation" as const),
  from,
  to,
  field,
  required: false,
});
const ACCOUNTS = "accounts.accounts";
const STRUCTURE: Structure = {
  blocks: [{ key: "base", names: names("Module de base") }],
  tables: [
    table(ACCOUNTS, "object", "account", "Comptes"),
    table("accounts.addresses", "part", "account", "Adresses"),
    table("accounts.address_types", "list", "address_type", "Types"),
    table("contacts.contacts", "object", "contact", "Contacts"),
    table("contacts.emails", "part", "contact", "E-mails"),
    {
      ...table("jobs", "relation", "contact", "Liens"),
      target: "contacts.links",
      fields: [text("job_title", "Fonction")],
    },
  ],
  links: [
    link("parent", ACCOUNTS, ACCOUNTS, "parent_id"),
    { ...link("part", "accounts.addresses", ACCOUNTS, "account_id"), kind: "part" },
    link("type", "accounts.addresses", "accounts.address_types", "kind"),
    link("jobs", "contacts.contacts", ACCOUNTS),
    { ...link("emails", "contacts.emails", "contacts.contacts", "contact_id"), kind: "part" },
  ],
};
const field = (id: string, schema_id: string, nested: string | null = null): Field => ({
  id,
  schema_id,
  key: id,
  column_name: null,
  labels: { fr: id },
  type: nested ? "object" : "text",
  multiple: false,
  required: false,
  list: null,
  nested_schema_id: nested, target: null,
  format: null,
  masked: false, visible_characters: 4, seen_by: [], needs_approval: false, approvers: [], accepts: null, max_size: null, formula: null, numbering: null, among_team: null, opens_record: false, tells_history: false, only_one: false, always_one: false, personal: false, searchable: false,
  norm: null,
  minimum: null,
  maximum: null, guard: null, search_guard: null,
  position: 0,
  archived_at: null,
});
const schema = (id: string, target: string | null, fields: Field[]): ExtendedSchema => ({
  id,
  target,
  fields,
  lists: [],
  norms: [],
  name: id,
  created_at: "",
  archived_at: null,
});
const SCHEMAS = [
  schema("s", "accounts", [
    field("size", "s"),
    field("sites", "s", "n"),
    { ...field("old", "s"), archived_at: "2026-12-28T00:00:00Z" },
  ]),
  schema("n", null, [field("city", "n")]),
];
const scope = (object: string, can: (permission: string) => boolean = () => true) =>
  scopeOf(STRUCTURE, SCHEMAS, [], object, can);

test("the fields that tell who someone is are marked", () => {
  const change = { key: "change_personal", names: names(""), off: null } as const;
  const personal = { supplied: { jobs: { job_title: { personal: true, change } } }, added: ["sites"] };
  const marked = (object: string) =>
    diagramOf(scope(object)!, personal).tables.flatMap(({ fields }) =>
      fields.flatMap(({ key, mark }) => (mark ? [`${key} ${mark}`] : [])),
    );
  // What a link holds is drawn in the table that it starts from.
  expect(marked("contact")).toEqual(["job_title RGPD", "sites RGPD"]);
  expect(marked("account")).toEqual(["sites RGPD", "job_title RGPD"]);
});

test("the fields that are searched are marked", () => {
  const change = { key: "change_searchable", names: names(""), off: null } as const;
  const supplied = { jobs: { job_title: { searchable: true, change } } };
  const marked = (object: string) =>
    diagramOf(scope(object)!, undefined, undefined, { supplied, added: ["sites"] }).tables.flatMap(
      ({ fields }) => fields.flatMap(({ key, searched }) => (searched ? [key] : [])),
    );
  expect(marked("contact")).toEqual(["job_title", "sites"]);
});

test("an object comes with what is linked to it", () => {
  const { tables, links } = diagramOf(scope("account")!);
  expect(tables.map(({ title, column }) => [title, column])).toEqual([
    ["Comptes", "left"],
    ["Contacts", "left"],
    ["Adresses", "right"],
    ["Types", "right"],
  ]);
  // With the one that the object has with itself, but none of the other object.
  expect(links.map(({ key }) => key)).toEqual(["parent", "part", "type", "jobs"]);
  expect(links[3]!.ends).toEqual(["n", "n"]);
  // What an archived field was is not in the records any more.
  expect(tables[0]!.fields.map(({ label }) => label)).toEqual(["Nom", "size", "sites"]);
  expect(tables[1]!.fields.map(({ label }) => label)).toEqual(["Nom", "Fonction"]);
  expect(linkName(scope("account")!, STRUCTURE.links[1]!)).toBe("Adresses → Comptes");
  expect(scope("address_type")).toBeNull();
});

test("a list that cannot be read is left out, with its links", () => {
  const { tables, links } = scope("account", () => false)!;
  expect(tables.map(({ key }) => key)).not.toContain("accounts.address_types");
  expect(links.map(({ key }) => key)).toEqual(["parent", "part", "jobs"]);
  expect(nativeFields(scope("account")!, tables[0]!)).toHaveLength(1);
});

test("a field of a group is found, and its group highlighted", () => {
  const account = scope("account")!;
  const accounts = tableOf(account, ACCOUNTS)!;
  expect(addedField(account, accounts, "city")?.field.key).toBe("city");
  expect(addedField(account, tableOf(account, "contacts.contacts")!, "city")).toBeUndefined();
  const selected = (id: string) =>
    selectionOf(account, { kind: "field", table: ACCOUNTS, field: id });
  expect(selected("city")).toEqual({ kind: "field", table: ACCOUNTS, field: "sites" });
  expect(selected("name")).toEqual({ kind: "field", table: ACCOUNTS, field: "name" });
});

test("what is added to a link is drawn in the table that it starts from", () => {
  const origins = { key: "origins", labels: { fr: "Origines" }, tree: false, own: true, module: null, values: [], former: [] };
  const since = field("since", "l");
  const origin: Field = { ...field("origin", "l"), type: "list", list: "origins" };
  const schemas = [...SCHEMAS, { ...schema("l", "contacts.links", [since, origin]), lists: [origins] }];
  const contact = scopeOf(STRUCTURE, schemas, [origins], "contact", () => true)!;
  const { tables, links } = diagramOf(contact);
  expect(tables.map(({ title }) => title)).toEqual(["Contacts", "Comptes", "E-mails", "Origines"]);
  const drawn = tables[0]!.fields.map(({ label, added }) => [label, added ?? false]);
  expect(drawn).toEqual([
    ["Nom", false],
    ["Fonction", false],
    ["since", true],
    ["origin", true],
  ]);
  expect(links.find(({ key }) => key === "origin")!.from.table).toBe("contacts.contacts");
  const found = addedField(contact, tableOf(contact, "contacts.contacts")!, "since")!;
  expect(found.table.key).toBe("jobs");
  // Wherever it is opened from, the same thing is highlighted.
  const chosen = { kind: "field", table: "contacts.contacts", field: "since" };
  for (const table of ["contacts.contacts", "jobs"]) {
    expect(selectionOf(contact, { kind: "field", table, field: "since" })).toEqual(chosen);
  }
  expect(selectionOf(contact, { kind: "table", table: "jobs" })).toEqual({ kind: "link", link: "jobs" });
  expect(listUsers(contact, "origins")[0]!.table!.key).toBe("jobs");
});

test("counts read as a sentence", async () => {
  const [accounts] = STRUCTURE.tables;
  expect(countOf(1, accounts!)).toBe("1 compte");
  expect(countOf(38, accounts!)).toBe("38 comptes");
  await load("de-DE");
  expect(countOf(2, { ...accounts!, names: names("Comptes", "Firmen") })).toBe("2 Firmen");
});

test("the list of an added field is in the diagram, linked to it", () => {
  const origins = {
    key: "origins",
    labels: { fr: "Origines" },
    tree: false,
    own: true, module: null,
    values: [],
    former: [],
  };
  const chosen = (id: string, schema_id: string, list: string, multiple: boolean): Field => ({
    ...field(id, schema_id),
    type: "list",
    list,
    multiple,
  });
  const lists = [origins, { ...origins, key: "accounts.address_types", own: false, module: null }];
  const [own, nested] = SCHEMAS;
  const schemas = [
    { ...own!, lists, fields: [...own!.fields, chosen("origin", "s", "origins", false)] },
    { ...nested!, lists, fields: [chosen("deep", "n", "accounts.address_types", true)] },
  ];
  // Whoever sees the records can read the lists that the tenant made.
  const account = scopeOf(STRUCTURE, schemas, lists, "account", () => false)!;
  const { tables, links } = diagramOf(account);
  expect(tables.map(({ title }) => title)).toEqual(["Comptes", "Contacts", "Adresses", "Origines"]);
  const [link] = links.filter(({ key }) => key === "origin");
  expect(link!.ends).toEqual(["n", "1"]);
  expect(linkName(account, account.links.find(({ key }) => key === "origin")!)).toContain("Origines");
  // From a group: its field in the table leads to the list.
  const all = scopeOf(STRUCTURE, schemas, lists, "account", () => true)!;
  expect(all.links.find(({ key }) => key === "deep")).toMatchObject({
    from: ACCOUNTS,
    to: "accounts.address_types",
    field: "sites",
  });
  expect(scopeOf(STRUCTURE, schemas, lists, "contact", () => true)!.tables).not.toContainEqual(
    expect.objectContaining({ key: "origins" }),
  );
});

test("a list of the tenant is found whatever uses it", () => {
  const list = (key: string, own = true) => ({
    key,
    labels: { fr: key },
    tree: false,
    own, module: null,
    values: [],
    former: [],
  });
  const lists = ["alone", "old", "deep", "theirs"].map((key) => list(key));
  const chosen = (id: string, schema_id: string, of: string, archived = false): Field => ({
    ...field(id, schema_id),
    type: "list",
    list: of,
    archived_at: archived ? "2026-12-30T00:00:00Z" : null,
  });
  const [own, nested] = SCHEMAS;
  const schemas = [
    { ...own!, lists, fields: [...own!.fields, chosen("a", "s", "old", true)] },
    { ...nested!, lists, fields: [chosen("b", "n", "deep")] },
    { ...schema("c", "contacts", [chosen("d", "c", "theirs"), chosen("e", "c", "old")]), lists },
  ];
  const account = scopeOf(STRUCTURE, schemas, [...lists, list("x.crm", false)], "account", () => true)!;
  expect(account.ownLists).toHaveLength(4);
  const users = (key: string) =>
    listUsers(account, key).map(({ field, table }) => [field.id, table?.object]);
  expect(users("alone")).toEqual([]);
  expect(users("old")).toEqual([
    ["a", "account"],
    ["e", "contact"],
  ]);
  expect(users("deep")).toEqual([["b", "account"]]);

  // Where each one opens: only what shows it can.
  const homes = lists.map(({ key }) => objectOf(account, key));
  expect(homes).toEqual(["account", "contact", "account", "contact"]);
  // One that no field has is beside the object, ready to be given to one.
  expect(scopeFor(account, "alone")).toBe(account);
  expect(account.tables.map(({ key }) => key)).toContain("alone");
  const elsewhere = lists.map((one) => ({ ...one, module: "sales" }));
  const { tables: shown } = scopeOf(STRUCTURE, schemas, elsewhere, "account", () => true)!;
  expect(shown.map(({ key }) => key)).not.toContain("alone");
  const { tables, links } = diagramOf(scopeFor(account, "theirs"));
  expect(tables.map(({ title, column }) => [title, column])).toEqual([["theirs", "left"]]);
  expect(links).toEqual([]);
  expect(scopeFor(account, "deep")).toBe(account);
  expect(scopeFor(account, "unknown")).toBe(account);

  // What the deletion of a field leaves without any.
  const left = (id: string) => {
    const fields = schemas.flatMap((one) => one.fields);
    return listsLeftBy(account, fields.find((one) => one.id === id)!).map(({ key }) => key);
  };
  expect([left("a"), left("d"), left("sites"), left("size")]).toEqual([[], ["theirs"], ["deep"], []]);
});

test("a norm belongs to no table, and tells the fields that have it", () => {
  const [own, ...others] = SCHEMAS;
  const [first, ...rest] = own!.fields;
  const schemas = [{ ...own!, fields: [{ ...first!, norm: "agency" }, ...rest] }, ...others];
  const account = scopeOf(STRUCTURE, schemas, [], "account", () => true)!;
  const users = normUsers(account, "agency");
  expect(users.map(({ field, table }) => [field.id, table?.key])).toEqual([[first!.id, ACCOUNTS]]);
  expect(normUsers(account, "other")).toEqual([]);
  expect(selectionOf(account, { kind: "norm", norm: "agency" })).toBeNull();
});

test("a link of an added field leads to an object, dotted when it is that of another module", () => {
  const deal = {
    ...table("m_sales.deal", "object", "m_sales:deal", "Opportunités"),
    block: "sales",
    target: "m_sales.deal",
  };
  const structure = { ...STRUCTURE, tables: [...STRUCTURE.tables, deal] };
  const account: Field = { ...field("account", "d"), type: "link", target: "accounts" };
  const before: Field = { ...field("before", "d"), type: "link", target: "m_sales.deal" };
  const schemas = [...SCHEMAS, schema("d", "m_sales.deal", [account, before])];
  const drawn = (object: string) => {
    const { tables, links } = diagramOf(scopeOf(structure, schemas, [], object, () => true)!);
    return {
      tables: tables.map(({ title, dotted }) => [title, dotted ?? false]),
      links: links.map(({ key, to, ends }) => [key, to, ...ends]),
      details: tables.find(({ key }) => key === "m_sales.deal")!.fields.map((one) => one.detail),
    };
  };
  expect(drawn("m_sales:deal")).toEqual({
    tables: [["Opportunités", false], ["Comptes", true]],
    links: [
      ["account", ACCOUNTS, "n", "1"],
      ["before", "m_sales.deal", "n", "1"],
    ],
    details: ["Texte", "Compte", "Opportunité"],
  });
  // To point at an object that nothing links yet, it is there for a while.
  const alone = scopeOf(structure, SCHEMAS, [], "m_sales:deal", () => true)!;
  const pointed = diagramOf(withTargets(alone, ["accounts", "m_sales.deal"]));
  expect(pointed.tables.map(({ key, passing }) => [key, passing ?? false])).toEqual([
    ["m_sales.deal", false],
    [ACCOUNTS, true],
  ]);
  // Seen from the account too, whose own tables are not dotted.
  const { tables } = drawn("account");
  expect(tables).toContainEqual(["Opportunités", true]);
  expect(tables).toContainEqual(["Adresses", false]);
});

test("what only some records have is drawn with the guard that tells which", () => {
  const key = "m_sales.base__accounts__score";
  const only = { ...link("score", key, ACCOUNTS, "owner_id"), kind: "specialization" as const };
  const structure = {
    ...STRUCTURE,
    tables: [...STRUCTURE.tables, { ...table(key, "part", "account", "Score"), target: key }],
    links: [...STRUCTURE.links, only],
  };
  const account = scopeOf(structure, SCHEMAS, [], "account", () => true)!;
  expect([...specializationsIn(account)]).toEqual([key]);
  const drawn = (guards: Map<string, string>) => {
    const { tables, links } = diagramOf(account, undefined, guards);
    return [tables.find((one) => one.key === key)!.label, links.find((one) => one.key === "score")!] as const;
  };
  const [label, guarded] = drawn(new Map([[key, "Prospect"]]));
  expect(label).toBe("Score, Spécialisation");
  expect(guarded).toMatchObject({ dashed: true, note: "si « Prospect »", ends: ["1", "1"] });
  expect(guarded.label).toBe("Score → Comptes, si « Prospect »");
  expect(drawn(new Map())[1].note).toBeUndefined();
});

test("what only some rows have is drawn from their table, or from the object that the link starts from", () => {
  const specialization = (key: string, name: string, object: string, host: string) => ({
    table: { ...table(key, "part", object, name), target: key },
    link: { ...link(`${key}.row_id`, key, host, "row_id"), kind: "specialization" as const },
  });
  const site = specialization("m_sales.site", "Établissement", "account", "accounts.addresses");
  const buyer = specialization("m_sales.buyer", "Acheteur", "contact", "jobs");
  const structure = {
    ...STRUCTURE,
    tables: [...STRUCTURE.tables, site.table, buyer.table],
    links: [...STRUCTURE.links, site.link, buyer.link],
  };
  const drawn = (object: string) => {
    const one = scopeOf(structure, SCHEMAS, [], object, () => true)!;
    const { links } = diagramOf(one);
    return links.filter(({ dashed }) => dashed).map(({ label, to }) => [label, to]);
  };
  const ofLink = ["Acheteur → Liens", "contacts.contacts"];
  expect(drawn("account")).toEqual([["Établissement → Adresses", "accounts.addresses"], ofLink]);
  expect(drawn("contact")).toEqual([ofLink]);
  const account = scopeOf(structure, SCHEMAS, [], "account", () => true)!;
  expect(hostOf(account, site.table)?.key).toBe("accounts.addresses");
  expect(hostOf(account, tableOf(account, "accounts.addresses")!)).toBeUndefined();
});
