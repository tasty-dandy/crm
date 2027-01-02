import { Fragment, useContext } from "react";
import { Link } from "react-router";
import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { Modules } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { named } from "../../i18n/names.ts";
import { Diagram } from "./diagrams/Diagram.tsx";
import { FileNames } from "./files/Files.tsx";
import { ownObjectOf } from "./keys.ts";
import { Masked } from "./Masked.tsx";
import type { ExtendedSchema } from "./schema.ts";
import { linkedRecord, valueText } from "./values.ts";

/** An object that links lead to, as its block shows it: its name, and where its records are. */
export function useTarget(target: string) {
  const { can } = useTenant();
  const permission = `${ownObjectOf(target)}.read`;
  const items = useContext(Modules).flatMap(({ menu }) => menu());
  const item = items.find((one) => one.permission === permission);
  return { label: item?.label ?? "", path: item && can(permission) ? item.path : null };
}

interface Props {
  field: Field;
  value: JsonValue;
  schemas: ExtendedSchema[];
}

/** A value of a field. That of a link opens its record, a diagram is drawn, a file
 * opens, and a masked one is
 * shown on demand. */
export function FieldText({ field, value, schemas }: Props) {
  if (field.format === "mermaid") {
    const texts = (Array.isArray(value) ? value : [value]).map(String);
    return texts.map((text, index) => (
      // Never reordered here, and without any identity of their own.
      // oxlint-disable-next-line react/no-array-index-key
      <Diagram key={index} text={text} name={named(field.labels)} />
    ));
  }
  if (field.type === "file") return <FileNames {...{ field, value, schemas }} />;
  const text = valueText(field, value, schemas);
  if (field.masked) return <Masked key={text} field={field} text={text} />;
  if (Array.isArray(value) && field.type === "link") {
    return value.map((one, index) => (
      <Fragment key={String(one)}>
        {index > 0 && ", "}
        <FieldText {...{ field, schemas }} value={one} />
      </Fragment>
    ));
  }
  const record = field.type === "link" && linkedRecord(field, value, schemas);
  return record ? (
    <ToRecord target={field.target!} id={record.id}>
      {text}
    </ToRecord>
  ) : (
    text
  );
}

/** A link to a record, for whoever can see it. */
export function ToRecord({ target, id, children }: { target: string; id: string; children: string }) {
  const { path } = useTenant();
  const to = useTarget(target).path;
  return to === null ? (
    children
  ) : (
    <Link className="link" to={path(`${to}/${id}`)}>
      {children}
    </Link>
  );
}
