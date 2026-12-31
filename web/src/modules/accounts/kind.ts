import type { Address } from "../../api/types/Address.ts";
import type { FormatCountry } from "../../api/types/FormatCountry.ts";
import type { FormatKind } from "../../api/types/FormatKind.ts";
import type { Status } from "../../api/types/Status.ts";
import { t } from "../../i18n/index.ts";
import { columnNames } from "../../i18n/names.ts";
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
  "industry",
  "website",
  "country",
  "registration_number",
  "vat_number",
  "parent_id",
] as const;
export type AccountField = (typeof FIELDS)[number];

/** What the country calls the number of a company. */
function registrationNumber(country: unknown): string | undefined {
  const names: Partial<Record<string, string>> = t.formats.registrationNumber;
  return names[String(country)];
}

/** Tells that a value which stays is not as its country writes it. */
export function offFormat(kind: FormatKind, country: string | null): string | undefined {
  const written = t.formats.written[kind][country as FormatCountry];
  return written && t.formats.notOne(written[0]);
}

export const ACCOUNTS: RecordKind<AccountField> = {
  name: "accounts",
  one: "account",
  path: "comptes",
  icon: "building",
  color: "blue",
  fields: FIELDS,
  get labels() {
    return columnNames("accounts", FIELDS);
  },
  labelIn: (key, { country }) =>
    key === "registration_number" ? registrationNumber(country) : undefined,
  required: ["name", "status"],
  opaque: ["parent_id"],
  get texts() {
    return t.accounts.kind;
  },
};

/** Table of the addresses, and name of their fields in the schemas. */
export const ADDRESSES = "accounts.addresses";

/** The city of an account: of its main address, or of the one that is most like it. */
export const cityOf = (addresses: Address[]) =>
  (
    addresses.find(({ is_primary }) => is_primary) ??
    addresses.find(({ kind }) => kind === "billing") ??
    addresses[0]
  )?.city;

/** What addresses are used for. */
export const ADDRESS_TYPES: TypeListKind = {
  record: ACCOUNTS.name,
  path: "address-types",
};
