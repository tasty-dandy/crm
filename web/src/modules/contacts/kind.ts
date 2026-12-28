import { t } from "../../i18n/index.ts";
import { columnNames } from "../../i18n/names.ts";
import type { RecordKind } from "../records/kind.ts";

const FIELDS = ["first_name", "last_name"] as const;
export type ContactField = (typeof FIELDS)[number];

export const CONTACTS: RecordKind<ContactField> = {
  name: "contacts",
  one: "contact",
  values: "contacts.extended_values",
  path: "contacts",
  icon: "person",
  color: "pink",
  fields: FIELDS,
  get labels() {
    return columnNames("contacts", FIELDS);
  },
  required: ["last_name"],
  get past() {
    return t.contacts.former;
  },
  get texts() {
    return t.contacts.kind;
  },
};

/** What someone does in an account. */
export const jobTitleLabel = () => columnNames("contacts", ["job_title"]).job_title;

export function fullName({
  first_name,
  last_name,
}: {
  first_name: string | null;
  last_name: string;
}): string {
  return first_name ? `${first_name} ${last_name}` : last_name;
}
