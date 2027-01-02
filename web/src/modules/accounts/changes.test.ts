import { expect, test } from "vitest";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { Event } from "../../api/types/Event.ts";
import type { Field } from "../../api/types/Field.ts";
import { authorOf, differences, originOf, toldOnce } from "../records/changes.ts";
import { draftOf, inputOf, isTouched, merge } from "../records/form.ts";
import { labelOf, type Words } from "../records/kind.ts";
import { describe, ownWords } from "./changes.ts";
import { type AccountField, ACCOUNTS, cityOf, offFormat } from "./kind.ts";

const account: AccountDetail = {
  id: "1",
  name: "Brasserie",
  status: "prospect",
  country: null,
  registration_number: null,
  vat_number: null,
  website: "a.fr",
  industry: null,
  parent_id: null,
  assigned_user_id: null,
  version: 1,
  created_at: "",
  updated_at: "",
  archived_at: null,
  addresses: [],
  off_format: [],
  specializations: [],
  extended: { size: 10 },
};
const size: Field = {
  id: "f",
  schema_id: "s",
  key: "size",
  labels: { fr: "Effectif" },
  type: "number",
  multiple: false,
  required: false,
  list: null,
  nested_schema_id: null, target: null, format: null, masked: false, visible_characters: 4, seen_by: [], needs_approval: false, approvers: [], accepts: null, max_size: null, formula: null, numbering: null, among_team: null, opens_record: false, tells_history: false, only_one: false, always_one: false, personal: false, searchable: false, norm: null, minimum: null, maximum: null, guard: null, search_guard: null,
  position: 0,
  archived_at: null,
  column_name: "x_size",
};
const names = { member: (id: string) => `membre ${id}`, addressType: (key: string) => `type ${key}`, industry: (id: string) => `secteur ${id}`, country: (iso2: string) => `pays ${iso2}` };
const words: Words<AccountField> = { schemas: [], fields: [size], own: ownWords(names) };

function event(kind: string, changes: Partial<Event["changes"][number]>[]): Event {
  return {
    id: 1,
    operation_id: "",
    occurred_at: "",
    actor: "token:Site web",
    actor_name: null,
    connection: null,
    origin: null,
    origin_name: null,
    brought: null, of: null,
    merged_with: null,
    labels: null,
    sent: null,
    kind,
    changes: changes.map((change) => ({
      table_name: "accounts.accounts",
      row_id: "",
      action: "update",
      before: null,
      after: null,
      ...change,
    })),
  };
}

test("differences are told with the words of the screens", () => {
  const after = {
    ...account,
    website: null,
    assigned_user_id: "7",
    industry: "3",
    parent_id: "9",
    extended: { size: 12 },
  };
  const told = differences(ACCOUNTS, account, after, words);
  expect(told.map(({ label, text }) => `${label} : ${text}`)).toEqual([
    "Responsable : vide → membre 7",
    "Secteur : vide → secteur 3",
    "Site web : a.fr → vide",
    "Compte parent : modifié",
    "Effectif : 10 → 12",
  ]);
  const saved = { ...account, version: 2, updated_at: "x" };
  expect(differences(ACCOUNTS, account, saved, words)).toEqual([]);
});

test("the country gives its name to the number of the company", () => {
  const number = (country: string | null, registration_number: string) => ({ ...account, country, registration_number });
  const told = (after: AccountDetail) =>
    differences(ACCOUNTS, number("FR", "732829320"), after, words).map(({ label, text }) => `${label} : ${text}`);
  expect(told(number("FR", "404833048"))).toEqual(["SIREN : 732829320 → 404833048"]);
  expect(told(number("BE", "0400123416"))).toEqual([
    "Pays : pays FR → pays BE",
    "Numéro d'entreprise : 732829320 → 0400123416",
  ]);
  expect(labelOf(ACCOUNTS, "registration_number", { country: "GB" })).toBe("Company number");
  // Without a country, or with one whose formats nobody knows.
  expect(labelOf(ACCOUNTS, "registration_number", {})).toBe("Numéro d'entreprise");
  expect(labelOf(ACCOUNTS, "registration_number", { country: "GH" })).toBe("Numéro d'entreprise");
  expect(offFormat("postal_code", "FR")).toBe("Ce n'est pas un code postal français.");
});

test("events are told in plain words", () => {
  const status = { before: { status: "prospect" }, after: { status: "customer" } };
  const value = {
    before: { x_size: 10 },
    after: { x_size: 12 },
  };
  expect(describe(event("account.updated", [status]), words, names)).toMatchObject({
    verb: "a changé le statut",
    details: ["Prospect → Client"],
  });
  expect(describe(event("account.updated", [status, value]), words, names)).toMatchObject({
    verb: "a modifié la fiche",
    details: ["Statut : Prospect → Client", "Effectif : 10 → 12"],
  });
  const merged = { ...event("account.merged", [status]), merged_with: "b" };
  expect(describe(merged, words, names)).toMatchObject({
    details: ["Statut : Prospect → Client"],
    records: [{ target: "accounts", id: "b", object: "L'autre fiche" }],
  });
  // What changed is told once.
  const other = { ...event("account.updated", []), operation_id: "before" };
  expect(toldOnce([merged, event("account.updated", []), other])).toEqual([merged, other]);
  const gone = {
    table_name: "accounts.addresses",
    before: { kind: "billing", city: "Nantes" },
  };
  expect(describe(event("account.address_removed", [gone]), words, names).details).toEqual([
    "type billing, Nantes",
  ]);
  const created = event("account.created", []);
  expect([authorOf(created), originOf(created)]).toEqual(["Site web", null]);
  const byKey = { ...created, actor: "user:1", actor_name: "Zoé", connection: "Site web" };
  expect(authorOf(byKey)).toBe("Zoé, via Site web");
  const reaction = { ...created, actor: "system:sales.next", origin: "user:1", origin_name: "Zoé" };
  expect([authorOf(reaction), originOf(reaction)]).toEqual(["Le système", "Zoé"]);
});

test("the properties of an address are told with it", () => {
  const hours = { ...size, id: "h", key: "hours", labels: { fr: "Horaires" }, type: "text" as const, column_name: "x_hours" };
  const schema = { id: "s", target: "accounts.addresses", name: "", fields: [hours], lists: [], norms: [], created_at: "", archived_at: null };
  const own = { ...words, schemas: [schema] };
  const row = { table_name: "accounts.addresses", row_id: "a" };
  const address = { kind: "billing", city: "Nantes" };
  // Its own columns are saved first, then its properties.
  const changes = [
    { ...row, before: { ...address, x_hours: "8 h" }, after: { ...address, city: "Brest", x_hours: "8 h" } },
    { ...row, before: { ...address, city: "Brest", x_hours: "8 h" }, after: { ...address, city: "Brest", x_hours: "7 h" } },
  ];
  expect(describe(event("account.address_updated", changes), own, names).details).toEqual([
    "type billing, Brest",
    "Horaires : 8 h → 7 h",
  ]);
});

test("both addresses are told when one takes what the other had", () => {
  const billing = { ...size, id: "b", key: "billing", labels: { fr: "Facturation" }, type: "boolean" as const, column_name: "x_billing" };
  const schema = { id: "s", target: "accounts.addresses", name: "", fields: [billing], lists: [], norms: [], created_at: "", archived_at: null };
  const own = { ...words, schemas: [schema] };
  const row = (row_id: string, city: string, was: object | null, is: object | null) => ({
    table_name: "accounts.addresses",
    row_id,
    before: was && { kind: "other", city, ...was },
    after: is && { kind: "other", city, ...is },
  });
  const told = (kind: string, ...changes: ReturnType<typeof row>[]) =>
    describe(event(`account.address_${kind}`, changes as never), own, names).details;
  const [yes, no] = [{ x_billing: true }, { x_billing: false }];
  expect(told("updated", row("l", "Lyon", yes, no), row("n", "Nantes", no, yes))).toEqual([
    "type other, Nantes",
    "Facturation : Non → Oui",
    "type other, Lyon · Facturation : Oui → Non",
  ]);
  expect(told("removed", row("n", "Nantes", yes, null), row("l", "Lyon", no, yes))).toEqual([
    "type other, Nantes",
    "type other, Lyon · Facturation : Non → Oui",
  ]);
});

test("another main address tells which one it replaces", () => {
  const row = (row_id: string, before: object | null, after: object | null) => ({
    table_name: "accounts.addresses",
    row_id,
    before: before as never,
    after: after as never,
  });
  const nantes = { kind: "billing", city: "Nantes" };
  const brest = { kind: "shipping", city: "Brest" };
  const main = { is_primary: true };
  const not = { is_primary: false };
  const told = (kind: string, ...changes: ReturnType<typeof row>[]) =>
    describe(event(`account.address_${kind}`, changes), words, names).details;
  const left = row("n", { ...nantes, ...main }, { ...nantes, ...not });
  expect(told("updated", left, row("b", { ...brest, ...not }, { ...brest, ...main }))).toEqual([
    "type shipping, Brest",
    "Adresse principale : Non → Oui",
    "type billing, Nantes n'est plus l'adresse principale",
  ]);
  expect(told("added", left, row("b", null, { ...brest, ...main }))).toEqual([
    "type shipping, Brest",
    "Adresse principale : Oui",
    "type billing, Nantes n'est plus l'adresse principale",
  ]);
  expect(told("updated", left)).toEqual(["type billing, Nantes", "Adresse principale : Oui → Non"]);
  expect(told("removed", row("n", { ...nantes, ...main }, null))).toEqual([
    "type billing, Nantes",
    "Adresse principale : Oui",
  ]);
  const verified = (is_verified: boolean) => ({ ...nantes, is_verified });
  expect(told("updated", row("n", verified(false), verified(true)))).toEqual([
    "type billing, Nantes",
    "Adresse reconnue.",
  ]);
  expect(told("added", row("n", null, verified(true)))).toEqual(["type billing, Nantes"]);
  // From before there were main addresses.
  expect(told("updated", row("n", nantes, { ...nantes, ...not }))).toEqual(["type billing, Nantes"]);
});

test("the city is the one of the main address, if there is one", () => {
  const address = (city: string, kind: string, is_primary = false) => ({
    id: city, kind, line1: "", line2: null, postal_code: null, city, country: "FR", is_primary,
    is_verified: false, latitude: null, longitude: null, is_position_outdated: false,
  });
  const [lyon, nantes] = [address("Lyon", "other"), address("Nantes", "billing")];
  expect(cityOf([])).toBeUndefined();
  expect(cityOf([lyon])).toBe("Lyon");
  expect(cityOf([lyon, nantes])).toBe("Nantes");
  expect(cityOf([lyon, nantes, address("Brest", "shipping", true)])).toBe("Brest");
});

test("the properties of the time are still told", () => {
  // Deleted since, it has no name any more.
  const old = { before: { x_note: "a" }, after: { x_note: null } };
  expect(describe(event("account.updated", [old]), words, names).details).toEqual([
    "Une propriété supprimée depuis : modifié",
  ]);
  // A column added or dropped in between changes nothing.
  const name = { before: { name: "a", x_size: null, x_note: null }, after: { name: "b" } };
  expect(describe(event("account.updated", [name]), words, names).details).toEqual(["Nom : a → b"]);
});

test("a merge keeps what was typed and takes the rest", () => {
  const draft = (changes: Partial<AccountDetail>) =>
    draftOf(ACCOUNTS, { ...account, ...changes }, [size], []);
  const base = draft({});
  const mine = draft({ name: "Ma brasserie", website: "c.fr" });
  const theirs = draft({ website: "b.fr", industry: "9", extended: { size: 12 } });
  expect(merge(ACCOUNTS, base, mine, theirs)).toMatchObject({
    name: "Ma brasserie",
    website: "c.fr",
    industry: "9",
    extended: { size: "12" },
  });
  expect(isTouched(base, mine, "website")).toBe(true);
  expect(isTouched(base, mine, "extended.size")).toBe(false);
});

test("only what is required is sent when empty", () => {
  const draft = { ...draftOf(ACCOUNTS, account, [size], []), name: "", website: "" };
  expect(inputOf(ACCOUNTS, draft, [size], [])).toMatchObject({ name: "", website: null });
});
