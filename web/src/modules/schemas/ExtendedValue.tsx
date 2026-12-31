import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { FieldText } from "./FieldText.tsx";
import type { ExtendedSchema } from "./schema.ts";
import { isObject, nestedFields, type Values, valueText } from "./values.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

interface Props {
  fields: Field[];
  values: Values;
  schemas: ExtendedSchema[];
}

/** The properties of a record. Archived ones only show if they have a value. */
export function ExtendedValues({ fields, values, schemas }: Props) {
  return (
    <dl className="facts">
      {fields
        .filter((field) => !field.archived_at || values[field.key] !== undefined)
        .map((field) => (
          <div key={field.id} className={field.type === "object" ? "full" : undefined}>
            <dt>{named(field.labels)}</dt>
            <dd>
              <Value field={field} value={values[field.key]} schemas={schemas} />
            </dd>
          </div>
        ))}
    </dl>
  );
}

function Value({
  field,
  value,
  schemas,
}: {
  field: Field;
  value: JsonValue | undefined;
  schemas: ExtendedSchema[];
}) {
  if (value === undefined || value === null) return <span className="plain muted">{t.common.notFilled}</span>;
  if (field.type !== "object") {
    return (
      <span className="pre">
        <FieldText {...{ field, value, schemas }} />
      </span>
    );
  }
  const rows = (Array.isArray(value) ? value : [value]).filter(isObject);
  const columns = nestedFields(field, schemas).filter(
    (nested) => !nested.archived_at || rows.some((row) => row[nested.key] !== undefined),
  );
  return (
    <div className="inner-table plain">
      <table>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column.id} scope="col">
                {named(column.labels)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            // Never reordered here, and without any identity of their own.
            // oxlint-disable-next-line react/no-array-index-key
            <tr key={index}>
              {columns.map((column) => {
                const cell = row[column.key];
                return (
                  <td key={column.id} className="pre">
                    {cell === undefined ? "–" : valueText(column, cell, schemas)}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
