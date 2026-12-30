import type { ReachInput } from "../../api/types/ReachInput.ts";
import { t } from "../../i18n/index.ts";
import type { Field } from "../../api/types/Field.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { type DraftObject, valuesOf } from "../schemas/values.ts";
import type { TypeListKind } from "../schemas/typeLists.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { CONTACTS } from "./kind.ts";

/** E-mails or phones: someone has any number of each. */
export interface Channel {
  /** Its name in a contact, and in its address on the server. */
  name: "emails" | "phones";
  /** Its table. */
  table: "contacts.emails" | "contacts.phones";
  /** Start of the name of its events. */
  event: string;
  types: TypeListKind;
  icon: IconName;
  color: Color;
  /** Of the input: a phone shows the right keyboard. */
  input: string;
  readonly texts: typeof t.contacts.emails;
}

export const EMAILS: Channel = {
  name: "emails",
  table: "contacts.emails",
  event: "contact.email",
  types: { record: CONTACTS.name, path: "email-types" },
  icon: "mail",
  color: "purple",
  // Checked by the server, which explains what is wrong.
  input: "text",
  get texts() {
    return t.contacts.emails;
  },
};

export const PHONES: Channel = {
  name: "phones",
  table: "contacts.phones",
  event: "contact.phone",
  types: { record: CONTACTS.name, path: "phone-types" },
  icon: "phone",
  color: "green",
  input: "tel",
  get texts() {
    return t.contacts.phones;
  },
};

export const CHANNELS = [EMAILS, PHONES];

/** An e-mail or a phone being typed. */
export interface ReachRow extends Omit<ReachInput, "extended"> {
  extended: DraftObject;
  /** Tells the rows apart, on this page only. */
  id: number;
}

let lastId = 0;
/** `start`: what it has before anything is typed. */
export const emptyRow = (start: Partial<Omit<ReachRow, "id">> & { kind: string }): ReachRow => ({
  value: "",
  extended: {},
  ...start,
  id: ++lastId,
});

/** Without the rows left empty. */
export const filledRows = (rows: ReachRow[]) => rows.filter(({ value }) => value.trim());

/** `fields`: those asked under each row. */
export const reachesOf = (
  rows: ReachRow[],
  fields: Field[],
  schemas: ExtendedSchema[],
): ReachInput[] =>
  filledRows(rows).map(({ kind, value, extended }) => ({
    kind,
    value,
    extended: valuesOf(fields, extended, schemas),
  }));
