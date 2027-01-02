/** What a transaction would do with a message, in the words of the screens. */
import type { TransactionStep } from "../../api/types/TransactionStep.ts";
import type { TransactionTrialRow } from "../../api/types/TransactionTrialRow.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { t } from "../../i18n/index.ts";
import { columnName, named } from "../../i18n/names.ts";
import { arrow, same } from "../records/changes.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeFields, valueText } from "../schemas/values.ts";
import { IN_CHARGE, NAME, writable } from "./steps.ts";

export interface TriedRow {
  /** What tells it from the others. `null` when nothing does, or when it is not for who tries. */
  title: string | null;
  /** What it holds, or only what changes in a record that is there. */
  values: { key: string; label: string; text: string }[];
}

interface Shown {
  key: string;
  label: string;
  text: (value: JsonValue) => string;
}

/** What the values of the program are called, by table and field. Nothing: as they are. */
export type WordOf = (table: string, field: string, value: JsonValue) => string | undefined;

/** What names a record of these tables. */
const TITLES = [NAME, "first_name", "last_name"];


export function triedRow(
  row: TransactionTrialRow,
  steps: TransactionStep[],
  schemas: ExtendedSchema[],
  wordOf: WordOf,
): TriedRow {
  const schema = schemas.find((one) => one.target === row.table && one.archived_at === null);
  const fields: Shown[] = [
    ...(writable(row.table)?.fields ?? [NAME, IN_CHARGE]).map((key) => ({
      key,
      label: columnName(writable(row.table) ? row.table : "accounts", key) ?? key,
      text: (value: JsonValue) => wordOf(row.table, key, value) ?? String(value),
    })),
    ...activeFields(schema).map((field) => ({
      key: field.key,
      label: named(field.labels),
      text: (value: JsonValue) => valueText(field, value, schemas),
    })),
  ];
  const { before, after, effect } = row;
  const now = after ?? before ?? {};
  const textOf = (from: typeof now | null, { key, text }: Shown) => {
    const value = from?.[key];
    return value === undefined || value === null ? null : text(value);
  };
  // Its name, its key, or the first thing that it says.
  const keys = steps[row.step - 1]?.key ?? [];
  const held = (field: Shown) => textOf(now, field) !== null;
  const itsName = fields.filter(({ key }) => TITLES.includes(key)).filter(held);
  const byKey = fields.filter(({ key }) => keys.includes(key)).filter(held);
  const titles = [itsName, byKey, fields.filter(held).slice(0, 1)].find(({ length }) => length > 0) ?? [];
  const title = titles.map((field) => textOf(now, field)).join(titles === itsName ? " " : " · ") || null;
  if (effect === "changed" && before) {
    const changed = fields.filter(({ key }) => !same(before[key] ?? null, after?.[key] ?? null));
    const values = changed.map((field) => {
      const [was, is] = [textOf(before, field), textOf(after, field)];
      return { key: field.key, label: field.label, text: was === is ? t.records.contentChanged : arrow(was, is) };
    });
    return { title, values };
  }
  if (effect === "unchanged" || effect === "archived") return { title, values: [] };
  const others = fields.filter((field) => held(field) && !titles.includes(field));
  return { title, values: others.map((field) => ({ key: field.key, label: field.label, text: textOf(now, field)! })) };
}
