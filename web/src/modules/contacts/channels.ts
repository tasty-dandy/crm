import type { ReachInput } from "../../api/types/ReachInput.ts";
import { t } from "../../i18n/index.ts";
import type { TypeListKind } from "../schemas/typeLists.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { CONTACTS } from "./kind.ts";

/** E-mails or phones: someone has any number of each. */
export interface Channel {
  /** Its name in a contact, and in its address on the server. */
  name: "emails" | "phones";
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
  event: "contact.email",
  types: {
    record: CONTACTS.name,
    path: "email-types",
    get texts() {
      return t.contacts.emailTypes;
    },
  },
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
  event: "contact.phone",
  types: {
    record: CONTACTS.name,
    path: "phone-types",
    get texts() {
      return t.contacts.phoneTypes;
    },
  },
  icon: "phone",
  color: "green",
  input: "tel",
  get texts() {
    return t.contacts.phones;
  },
};

export const CHANNELS = [EMAILS, PHONES];

/** An e-mail or a phone being typed. */
export interface ReachRow extends ReachInput {
  /** Tells the rows apart, on this page only. */
  id: number;
}

let lastId = 0;
export const emptyRow = (kind: string): ReachRow => ({ id: ++lastId, kind, value: "" });

/** Without the rows left empty. */
export const filledRows = (rows: ReachRow[]) => rows.filter(({ value }) => value.trim());

export const reachesOf = (rows: ReachRow[]): ReachInput[] =>
  filledRows(rows).map(({ kind, value }) => ({ kind, value }));
