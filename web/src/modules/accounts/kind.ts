import type { Status } from "../../api/types/Status.ts";
import { t } from "../../i18n/index.ts";
import { columnName, columnNames } from "../../i18n/names.ts";
import type { RecordKind } from "../records/kind.ts";
import type { TypeListKind } from "../schemas/typeLists.ts";

export function statusOptions() {
  return (["prospect", "customer", "inactive"] satisfies Status[]).map((status) => ({
    value: status,
    label: t.accounts.statuses[status],
  }));
}

const FIELDS = [
  "name",
  "status",
  "assigned_user_id",
  "industry_id",
  "website",
  "registration_number",
  "vat_number",
  "parent_id",
] as const;
export type AccountField = (typeof FIELDS)[number];

export const ACCOUNTS: RecordKind<AccountField> = {
  name: "accounts",
  one: "account",
  values: "accounts.account_extended_values",
  path: "comptes",
  icon: "building",
  color: "blue",
  fields: FIELDS,
  get labels() {
    return columnNames("accounts", FIELDS);
  },
  required: ["name", "status"],
  opaque: ["parent_id"],
  get past() {
    return {
      phone: t.accounts.formerPhone,
      // It was a text.
      industry: columnName("accounts", "industry_id")!,
    };
  },
  get texts() {
    return t.accounts.kind;
  },
};

/** What addresses are used for. */
export const ADDRESS_TYPES: TypeListKind = {
  record: ACCOUNTS.name,
  path: "address-types",
  get texts() {
    return t.accounts.addressTypes;
  },
};
