import { t } from "../../i18n/index.ts";
import { columnNames } from "../../i18n/names.ts";
import type { RecordKind } from "../records/kind.ts";

const FIELDS = ["first_name", "last_name", "email", "phone", "mobile"] as const;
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
  get texts() {
    return t.contacts.kind;
  },
};

/** What someone does in an account. */
export const jobTitleLabel = () => columnNames("contacts", ["job_title"]).job_title;

/** Input types of its fields: a phone shows the right keyboard. */
export const INPUT_TYPES: Record<ContactField, string> = {
  first_name: "text",
  last_name: "text",
  // Checked by the server, which explains what is wrong.
  email: "text",
  phone: "tel",
  mobile: "tel",
};

export function fullName({
  first_name,
  last_name,
}: {
  first_name: string | null;
  last_name: string;
}): string {
  return first_name ? `${first_name} ${last_name}` : last_name;
}
