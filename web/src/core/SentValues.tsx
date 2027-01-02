import type { ReactNode } from "react";
import type { SentEvent } from "../api/types/SentEvent.ts";
import type { JsonValue } from "../api/types/serde_json/JsonValue.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { number } from "../i18n/words.ts";
import { calendarDate } from "../ui/format.ts";

/**
 * What an event that the company made held, in the words of the day when it was sent.
 * `children`: other rows.
 */
export function SentValues({ sent, children }: { sent: SentEvent; children?: ReactNode }) {
  const text = (kind: string, value: JsonValue): string => {
    if (Array.isArray(value)) return value.map((one) => text(kind, one)).join(", ");
    if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
    if (typeof value === "number") return number(value);
    return kind === "date" ? calendarDate(String(value)) : String(value);
  };
  return (
    <div className="scroll">
      <table className="inner-table">
        <tbody>
          {sent.fields.map(({ key, labels, type, chosen }) => {
            const value = sent.values[key];
            return (
              <tr key={key}>
                <th scope="row">{named(labels)}</th>
                <td>
                  {value === undefined || value === null ? (
                    <span className="muted">{t.records.empty}</span>
                  ) : chosen.length > 0 ? (
                    chosen.map(named).join(", ")
                  ) : (
                    text(type, value)
                  )}
                </td>
              </tr>
            );
          })}
          {children}
        </tbody>
      </table>
    </div>
  );
}
