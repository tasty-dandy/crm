import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { ReachInput } from "../../api/types/ReachInput.ts";
import { t } from "../../i18n/index.ts";
import type { Field } from "../../api/types/Field.ts";
import type { Specialization } from "../../api/types/Specialization.ts";
import { filledBy, propertyKey, restarted, startWith, typedIn } from "../presets/start.ts";
import { draftsIn, type SpecializationDrafts } from "../records/form.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { type DraftObject, draftsOf, type Values, valuesOf } from "../schemas/values.ts";
import type { TypeListKind } from "../schemas/typeLists.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { CONTACTS } from "./kind.ts";

/** E-mails or phones: someone has any number of each. */
export interface Channel {
  /** Its name in a contact, and in its address on the server. */
  name: "emails" | "phones";
  /** One of them, in the names of its actions. */
  one: "email" | "phone";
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
  one: "email",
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
  one: "phone",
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
export interface ReachRow extends Omit<ReachInput, "extended" | "specializations"> {
  extended: DraftObject;
  /** What only some of them have. */
  specializations: SpecializationDrafts;
  /** Tells the rows apart, on this page only. */
  id: number;
  /** What it started with. */
  preset: AvailablePreset | null;
  /** What a preset filled, or what was typed before another one. */
  filled: string[];
}

/** What the new rows of a channel start with, and what they can have. */
export interface RowKind {
  /** Type of a row, unless a preset gives one. */
  type: string;
  presets: AvailablePreset[];
  properties: Field[];
  schemas: ExtendedSchema[];
}

const startOf = ({ type, properties, schemas }: RowKind, preset: AvailablePreset | null) =>
  startWith({ fields: { kind: type, value: "" }, extended: {} }, preset, properties, schemas);

const contentOf = ({ kind, value, extended }: ReachRow) => ({ fields: { kind, value }, extended });

let lastId = 0;
export function newRow(rows: RowKind): ReachRow {
  const preset = rows.presets.find(({ is_default }) => is_default) ?? null;
  const { fields, extended } = startOf(rows, preset);
  return { ...fields, extended, specializations: {}, id: ++lastId, preset, filled: filledBy(preset) };
}

/** Another preset for a row: what was typed there stays. */
export function withPreset(
  rows: RowKind,
  row: ReachRow,
  preset: AvailablePreset | null,
): ReachRow {
  const [now, from] = [contentOf(row), startOf(rows, row.preset)];
  const { fields, extended } = restarted(now, from, startOf(rows, preset));
  const filled = [...filledBy(preset), ...typedIn(now, from)];
  return { ...row, ...fields, extended, preset, filled };
}

/** Whether its address or its number would be lost. */
export const isTyped = (rows: RowKind, row: ReachRow) =>
  row.value.trim() !== "" && row.value !== startOf(rows, row.preset).fields.value;

/** Asked under a row. The others are filled afterwards, on the page of the contact. */
export const askedIn = ({ properties }: RowKind, { filled }: ReachRow) =>
  properties.filter(({ key, required }) => required || filled.includes(propertyKey(key)));

/** What was typed, then what another contact has that is not there. */
export function completedRows(
  rows: RowKind,
  typed: ReachRow[],
  others: { kind: string; value: string; extended: Values; specializations: Specialization[] }[],
  offered: string[],
): ReachRow[] {
  const there = filledRows(typed);
  const known = new Set(there.map(({ value }) => value.trim().toLowerCase()));
  const added = others
    .filter(({ value }) => !known.has(value.toLowerCase()))
    .map(({ kind, value, extended, specializations }): ReachRow => {
      const row = newRow(rows);
      const has = rows.properties.filter(({ key }) => extended[key] !== undefined);
      return {
        ...row,
        // Withdrawn from its list since: the usual one.
        kind: offered.includes(kind) ? kind : row.kind,
        value,
        extended: { ...row.extended, ...draftsOf(has, extended, rows.schemas) },
        specializations: draftsIn(specializations.filter(({ active }) => active), rows.schemas),
        filled: [...row.filled, ...has.map(({ key }) => propertyKey(key))],
      };
    });
  const all = [...there, ...added];
  return all.length > 0 ? all : typed;
}

/** Without the rows left empty. */
export const filledRows = (rows: ReachRow[]) => rows.filter(({ value }) => value.trim());

/** What to send of a row, but for what only some of them have. */
export const reachOf = (row: ReachRow, of: RowKind): Omit<ReachInput, "specializations"> => ({
  kind: row.kind,
  value: row.value,
  extended: valuesOf(askedIn(of, row), row.extended, of.schemas),
});
