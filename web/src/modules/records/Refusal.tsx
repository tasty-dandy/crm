import { useEffect, useRef } from "react";
import { ApiError } from "../../api/client.ts";
import type { Field } from "../../api/types/Field.ts";
import { ErrorNote, messageOf } from "../../ui/controls.tsx";
import type { RecordKind } from "./kind.ts";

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
  const label = key ? fields.find((field) => field.key === key)?.label : kind.labels[field];
  return (
    <p role="alert" className="banner alert">
      <span>
        <strong>{label ?? field}</strong> : {messageOf(error)}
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
