import { useEffect, useState, type RefObject } from "react";
import { Link } from "react-router";
import { ApiError, isRefused } from "../../api/error.ts";
import type { Field } from "../../api/types/Field.ts";
import type { Labels } from "../../api/types/Labels.ts";
import { useTenant } from "../../core/tenant.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import { useTarget } from "../schemas/FieldText.tsx";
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
  specializations = [],
}: {
  kind: RecordKind<string>;
  error: unknown;
  fields: Field[];
  /** What was sent. */
  record?: Values;
  /** What was sent with the record, by its name there: its table, and its properties. */
  parts?: Record<string, { target: TableName; fields: Field[] }>;
  /** Those of its object. */
  specializations?: { key: string; labels: Labels; fields: Field[] }[];
}) {
  const field = error instanceof ApiError ? error.field : null;
  // Once it is refused because its field was removed, the form is drawn without it.
  const [blamed, setBlamed] = useState<{ error: unknown; name: string | null }>({
    error: null,
    name: null,
  });
  if (blamed.error !== error) {
    setBlamed({ error, name: field && propertyName(field, fields, specializations) });
  }
  if (isRefused(error, "unknown_property") && blamed.name) {
    return (
      <p role="alert" className="banner alert">
        {t.records.fieldRemoved(blamed.name)}
      </p>
    );
  }
  // Asked in a dialog: see `ArchivedTwins`.
  if (isRefused(error, "archived_twins") || isRefused(error, "similar_records")) return null;
  const same = error instanceof ApiError && error.reason?.reason === "duplicate" && error.reason.record;
  const opens = same && <OpenRecord target={same.target} id={same.id} />;
  // It names the fields itself.
  if (!field || isRefused(error, "duplicate")) {
    return (
      <>
        <ErrorNote error={error} />
        {opens}
      </>
    );
  }
  // `emails[0].value`: something in a list.
  const [column = field] = /^\w+/.exec(field) ?? [];
  const part = parts[column];
  // `specializations.failure.serial_number`: it has its own name besides that of its field.
  const [, within] = /^specializations\.(\w+)/.exec(field) ?? [];
  const specialization = specializations.find(({ key }) => key === within);
  if (specialization) {
    const key = field.split(".")[2]?.replace(/\[.*/, "");
    const its = specialization.fields.find((one) => one.key === key);
    return <Told label={[specialization, ...(its ? [its] : [])].map(({ labels }) => named(labels)).join(", ")} error={error} />;
  }
  const inside = part ? field.replace(/^\w+(\[\d+\])?\./, "") : field;
  const key = /^extended\.(\w+)/.exec(inside)?.[1];
  const property = (part?.fields ?? fields).find((field) => field.key === key);
  const label = property
    ? named(property.labels)
    : (labelOf(kind, column, record) ??
      (kind.made ? undefined : columnName(kind.name, column)) ??
      (part && columnName(part.target, inside)));
  return <Told label={label ?? field} error={error} />;
}

/** Name of the property that a path leads to, such as `extended.priority`. */
function propertyName(
  path: string,
  fields: Field[],
  specializations: { key: string; fields: Field[] }[],
): string | null {
  const [place, ...rest] = path.split(".");
  const its =
    place === "extended"
      ? fields
      : specializations.find(({ key }) => place === "specializations" && key === rest.shift())
          ?.fields;
  const key = rest[0]?.replace(/\[.*/, "");
  const property = its?.find((field) => field.key === key);
  return property ? named(property.labels) : null;
}

const Told = ({ label, error }: { label: string; error: unknown }) => (
  <p role="alert" className="banner alert">
    <span>
      <strong>{label}</strong>
      {t.common.colon}
      {messageOf(error)}
    </span>
  </p>
);

/** Opens a record beside what is being typed, for whoever can see it. */
function OpenRecord({ target, id }: { target: string; id: string }) {
  const { path } = useTenant();
  const to = useTarget(target).path;
  return (
    to !== null && (
      <div>
        <Link className="button" target="_blank" to={path(`${to}/${id}`)}>
          {t.duplicates.open}
        </Link>
      </div>
    )
  );
}

/** Takes the person to the value refused. */
export function useFocusOnRefusal(error: unknown, form: RefObject<HTMLFormElement | null>) {
  useEffect(() => {
    if (error) form.current?.querySelector<HTMLElement>("[aria-invalid]")?.focus();
  }, [error, form]);
}
