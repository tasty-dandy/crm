import { useEffect, useRef } from "react";
import type { Field } from "../../api/types/Field.ts";
import { ApiError } from "../../api/client.ts";
import { ErrorNote, messageOf } from "../../ui/controls.tsx";
import { OWN_FIELDS, type OwnField } from "./labels.ts";

/** Why the account was not saved, naming the property to blame. */
export function Refusal({ error, fields }: { error: unknown; fields: Field[] }) {
  const field = error instanceof ApiError ? error.field : null;
  if (!field) return <ErrorNote error={error} />;
  const key = /^extended\.(\w+)/.exec(field)?.[1];
  const label = key
    ? fields.find((field) => field.key === key)?.label
    : OWN_FIELDS[field as OwnField];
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
