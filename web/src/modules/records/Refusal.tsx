import { useEffect, useRef } from "react";
import { ApiError } from "../../api/error.ts";
import type { Field } from "../../api/types/Field.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import type { RecordKind } from "./kind.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { columnName, named } from "../../i18n/names.ts";

/** Why a record was not saved, naming the field to blame. */
export function Refusal({
  kind,
  error,
  fields,
}: {
  kind: RecordKind<string>;
  error: unknown;
  fields: Field[];
}) {
  const field = error instanceof ApiError ? error.field : null;
  if (!field) return <ErrorNote error={error} />;
  const key = /^extended\.(\w+)/.exec(field)?.[1];
  const property = fields.find((field) => field.key === key);
  // `emails[0].value`: something in a list.
  const column = /^\w+/.exec(field)?.[0] ?? field;
  const label = property ? named(property.labels) : columnName(kind.name, column);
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
