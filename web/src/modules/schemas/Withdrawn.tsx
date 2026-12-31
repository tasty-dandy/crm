/** What a record tells of the values it has, that were withdrawn from their list since. */
import { createContext, Fragment, type ReactNode, useContext } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { t } from "../../i18n/index.ts";
import { Button } from "../../ui/controls.tsx";
import { list } from "../../ui/format.ts";
import { FieldText } from "./FieldText.tsx";
import type { ExtendedSchema } from "./schema.ts";
import { withdrawnIn } from "./values.ts";

/** Whether a record is shown as it was: nothing is to be changed there. */
export const InThePast = createContext(false);

/** « À changer », after a value. */
export function ToChange() {
  if (useContext(InThePast)) return null;
  return (
    <>
      {" "}
      <span className="chip to-change">{t.records.toChange}</span>
    </>
  );
}

/** A value, and whether something in it is to be changed. */
export function WithMark({
  field,
  value,
  schemas,
  children,
}: {
  field: Field;
  value: JsonValue;
  schemas: ExtendedSchema[];
  children: ReactNode;
}) {
  return (
    <>
      {children}
      {withdrawnIn(field, value, schemas).length > 0 && <ToChange />}
    </>
  );
}

/** A value of a field, for the page of a record. Of several values, each one has its mark. */
export function MarkedText({
  field,
  value,
  schemas,
}: {
  field: Field;
  value: JsonValue;
  schemas: ExtendedSchema[];
}) {
  const values = field.type === "list" && Array.isArray(value) ? value : [value];
  return values.map((one, index) => (
    <Fragment key={field.type === "list" ? String(one) : field.id}>
      {index > 0 && ", "}
      <WithMark field={field} value={one} schemas={schemas}>
        <FieldText field={field} value={one} schemas={schemas} />
      </WithMark>
    </Fragment>
  ));
}

/** Under a value: which one is not offered any more, and how to choose another. */
export function ToChoose({
  names,
  label,
  onChoose,
}: {
  /** Those withdrawn. */
  names: string[];
  /** Of the field. */
  label: string;
  /** Nothing for who cannot change the record. */
  onChoose?: (() => void) | undefined;
}) {
  if (useContext(InThePast) || names.length === 0) return null;
  const each = [...new Set(names)];
  return (
    <span className="to-choose plain">
      <span className="muted">
        {t.records.noLongerOffered(list(each.map(t.records.quoted)), each.length)}
      </span>
      {onChoose && (
        <Button writes aria-label={t.records.chooseAnotherFor(label)} onClick={onChoose}>
          {t.records.chooseAnother}
        </Button>
      )}
    </span>
  );
}
