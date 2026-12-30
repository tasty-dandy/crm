import { t } from "../../i18n/index.ts";
import { columnNames } from "../../i18n/names.ts";
import type { RecordKind } from "../records/kind.ts";

/** Of someone, typed as text. */
export const NAMES = ["first_name", "last_name"] as const;
const FIELDS = [...NAMES, "assigned_user_id"] as const;
export type ContactField = (typeof FIELDS)[number];

export const CONTACTS: RecordKind<ContactField> = {
  name: "contacts",
  one: "contact",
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

/** Table of the links with accounts, and name of their fields in the schemas. */
export const LINKS = "contacts.links";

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
