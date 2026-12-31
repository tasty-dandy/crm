import { useEffect, useRef } from "react";
import { ApiError } from "../../api/error.ts";
import type { Field } from "../../api/types/Field.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import type { Values } from "../schemas/values.ts";
import { labelOf, type RecordKind } from "./kind.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { columnName, named, type TableName } from "../../i18n/names.ts";

/** Why a record was not saved, naming the field to blame. */
export function Refusal({
  kind,
  error,
  fields,
  record = {},
  parts = {},
}: {
  kind: RecordKind<string>;
  error: unknown;
  fields: Field[];
  /** What was sent. */
  record?: Values;
  /** What was sent with the record, by its name there: its table, and its properties. */
  parts?: Record<string, { target: TableName; fields: Field[] }>;
}) {
  const field = error instanceof ApiError ? error.field : null;
  if (!field) return <ErrorNote error={error} />;
  // `emails[0].value`: something in a list.
  const [column = field] = /^\w+/.exec(field) ?? [];
  const part = parts[column];
  const inside = part ? field.replace(/^\w+(\[\d+\])?\./, "") : field;
  const key = /^extended\.(\w+)/.exec(inside)?.[1];
  const property = (part?.fields ?? fields).find((field) => field.key === key);
  const label = property
    ? named(property.labels)
    : (labelOf(kind, column, record) ??
      (kind.made ? undefined : columnName(kind.name, column)) ??
      (part && columnName(part.target, inside)));
  return (
    <p role="alert" className="banner alert">
      <span>
        <strong>{label ?? field}</strong>
        {t.common.colon}
        {messageOf(error)}
      </span>
    </p>
  );
}

/** Takes the person to the value refused. */
export function useFocusOnRefusal(error: unknown) {
  const form = useRef<HTMLFormElement>(null);
  useEffect(() => {
    if (error) form.current?.querySelector<HTMLElement>("[aria-invalid]")?.focus();
  }, [error]);
  return form;
}
