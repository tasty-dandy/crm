import type { DeliveredField } from "../api/types/DeliveredField.ts";
import type { DeliveredRecord } from "../api/types/DeliveredRecord.ts";
import type { JsonValue } from "../api/types/serde_json/JsonValue.ts";
import type { Labels } from "../api/types/Labels.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { number } from "../i18n/words.ts";
import { arrow } from "../modules/records/changes.ts";
import { calendarDate } from "../ui/format.ts";

function text({ kind }: DeliveredField, value: JsonValue): string | null {
  if (value === null) return null;
  if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
  if (typeof value === "number") return number(value);
  // The names of a value of a list.
  if (typeof value === "object") return named(value as Labels);
  return kind === "date" ? calendarDate(value) : value;
}

/** « Abonnement Équipe, Prix : 79 → 85 ». Of one that is `kept`, what stays. */
export function recordText({ name, old_name, fields }: DeliveredRecord, kept = false): string {
  const details = fields.map((field) => {
    const [before, after] = [text(field, field.before), text(field, field.after)];
    const what = !field.short
      ? t.journal.hidden
      : kept
        ? (after ?? t.common.notFilled)
        : arrow(before, after);
    return named(field.labels) + t.common.colon + what;
  });
  const formerly = old_name && !kept ? [t.reference.formerly(old_name)] : [];
  return [name, ...formerly, ...details].join(", ");
}
