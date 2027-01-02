/** What a list tells of the workflow of its records: their step, and how long they stay there. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { ListingColumn } from "../../api/types/ListingColumn.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { lasting } from "../../ui/format.ts";
import type { RecordKind } from "./kind.ts";

/** By id of a record, then by column. */
type Measures = Record<string, Record<string, JsonValue>>;

/** Whether a record is late is shown with the time that it is at its step. */
const lateBeside = (key: string) => (key.endsWith(".since") ? key.replace(/since$/, "late") : null);

/** These records are read apart: the list itself does not wait for it. */
export function useMeasures(kind: RecordKind<string>, ids: string[], columns: ListingColumn[]) {
  const { tenant, api } = useTenant();
  const keys = columns.flatMap(({ key, measured }) =>
    measured ? [key, ...[lateBeside(key) ?? []].flat()] : [],
  );
  const asked = new URLSearchParams({ ids: ids.join(","), columns: [...new Set(keys)].join(",") });
  return useQuery({
    queryKey: [tenant.id, kind.name, "list", "measures", asked.toString()],
    queryFn: () => api<Measures>("GET", `/views/${encodeURIComponent(kind.one)}/measures?${asked}`),
    enabled: ids.length > 0 && keys.length > 0,
    placeholderData: keepPreviousData,
  }).data;
}

export function MeasuredCell({
  column: { key, labels, measured },
  values,
}: {
  column: ListingColumn;
  values: Record<string, JsonValue> | undefined;
}) {
  const value = values?.[key];
  const late = lateBeside(key);
  const text = () => {
    if (value === undefined || value === null) return values && "–";
    if (measured?.kind === "step") {
      const step = measured.steps.find((one) => one.key === value);
      return step ? named(step.labels) : String(value);
    }
    if (typeof value === "number") return lasting(value);
    return value ? t.common.yes : t.common.no;
  };
  return (
    <td data-label={named(labels)}>
      {late && values?.[late] === true && value !== null ? (
        <span className="chip grave" title={t.records.measured.tooLong}>
          {text()}
          <span className="visually-hidden"> ({t.records.measured.tooLong})</span>
        </span>
      ) : (
        text()
      )}
    </td>
  );
}

export function MeasuredFilter({
  measured,
  label,
  value,
  onChange,
}: {
  measured: NonNullable<ListingColumn["measured"]>;
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  const texts = t.records.measured;
  const choices =
    measured.kind === "step"
      ? measured.steps.map(({ key, labels }) => ({ key, name: named(labels) }))
      : [
          { key: "true", name: label },
          { key: "false", name: texts.not(label) },
        ];
  return (
    <select aria-label={label} value={value} onChange={({ target }) => onChange(target.value)}>
      <option value="">{texts.any(label)}</option>
      {choices.map(({ key, name }) => (
        <option key={key} value={key}>
          {name}
        </option>
      ))}
    </select>
  );
}
