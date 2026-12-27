import { expect, test } from "vitest";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { Event } from "../../api/types/Event.ts";
import type { Field } from "../../api/types/Field.ts";
import { authorOf, describe, differences, type Names } from "./changes.ts";
import { draftOfAccount, isTouched, merge } from "./form.ts";

const account: AccountDetail = {
  id: "1",
  name: "Brasserie",
  status: "prospect",
  registration_number: null,
  vat_number: null,
  website: null,
  phone: "01",
  industry: null,
  parent_id: null,
  assigned_user_id: null,
  version: 1,
  created_at: "",
  updated_at: "",
  archived_at: null,
  addresses: [],
  extended: { size: 10 },
};
const size: Field = {
  id: "f",
  schema_id: "s",
  key: "size",
  label: "Effectif",
  type: "number",
  multiple: false,
  required: false,
  options: [],
  nested_schema_id: null,
  position: 0,
  archived_at: null,
};
const names: Names = {
  schemas: [],
  fields: [size],
  member: (id) => `membre ${id}`,
  addressType: (key) => `type ${key}`,
};

function event(kind: string, changes: Partial<Event["changes"][number]>[]): Event {
  return {
    id: 1,
    operation_id: "",
    occurred_at: "",
    actor: "token:Site web",
    actor_name: null,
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
  const after = { ...account, phone: null, assigned_user_id: "7", extended: { size: 12 } };
  expect(differences(account, after, names).map(({ label, text }) => `${label} : ${text}`)).toEqual([
    "Responsable : vide → membre 7",
    "Téléphone : 01 → vide",
    "Effectif : 10 → 12",
  ]);
  expect(differences(account, { ...account, version: 2, updated_at: "x" }, names)).toEqual([]);
});

test("events are told in plain words", () => {
  const status = { before: { status: "prospect" }, after: { status: "customer" } };
  const value = {
    table_name: "accounts.account_extended_values",
    before: { field_id: "f", value: 10 },
    after: { field_id: "f", value: 12 },
  };
  expect(describe(event("account.updated", [status]), names)).toMatchObject({
    verb: "a changé le statut",
    details: ["Prospect → Client"],
  });
  expect(describe(event("account.updated", [status, value]), names)).toMatchObject({
    verb: "a modifié la fiche",
    details: ["Statut : Prospect → Client", "Effectif : 10 → 12"],
  });
  const gone = {
    table_name: "accounts.addresses",
    before: { kind: "billing", city: "Nantes" },
  };
  expect(describe(event("account.address_removed", [gone]), names).details).toEqual([
    "type billing, Nantes",
  ]);
  expect(authorOf(event("account.created", []))).toBe("Site web");
});

test("a merge keeps what was typed and takes the rest", () => {
  const draft = (changes: Partial<AccountDetail>) =>
    draftOfAccount({ ...account, ...changes }, [size], []);
  const base = draft({});
  const mine = { ...draft({ name: "Ma brasserie", phone: "03" }) };
  const theirs = draft({ phone: "02", industry: "Restauration", extended: { size: 12 } });
  expect(merge(base, mine, theirs)).toMatchObject({
    name: "Ma brasserie",
    phone: "03",
    industry: "Restauration",
    extended: { size: "12" },
  });
  expect(isTouched(base, mine, "phone")).toBe(true);
  expect(isTouched(base, mine, "extended.size")).toBe(false);
});
