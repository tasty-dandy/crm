import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { ExtendedSchema } from "./schema.ts";
import { FieldText } from "./FieldText.tsx";
import { PeopleValue } from "./People.tsx";
import { FilesShown } from "./files/Files.tsx";
import { CalculatedMark } from "./formula/Live.tsx";
import { CalculatedFrom } from "./formula/States.tsx";
import { isCalculated } from "./formula/pieces.ts";
import { leadsToPeople } from "./people.ts";
import { Pending } from "./Pending.tsx";
import { isWide } from "./types.ts";
import { isObject, nestedFields, type Values, valueText, withdrawnIn } from "./values.ts";
import { MarkedText, ToChoose, WithMark } from "./Withdrawn.tsx";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

interface Props {
  fields: Field[];
  values: Values;
  schemas: ExtendedSchema[];
  /** Another value for a field whose own was withdrawn. Nothing for who cannot change it. */
  onChoose?: ((field: Field) => void) | undefined;
}

/** The properties of a record. Archived ones only show if they have a value. */
export function ExtendedValues({ fields, values, schemas, onChoose }: Props) {
  return (
    <dl className="facts">
      {fields
        .filter((field) => !field.archived_at || values[field.key] !== undefined)
        .map((field) => (
          <div key={field.id} className={isWide(field) ? "full" : undefined}>
            <dt>
              {named(field.labels)}
              {isCalculated(field) && (
                <>
                  {" "}
                  <CalculatedMark />
                </>
              )}
            </dt>
            <dd>
              <Value field={field} value={values[field.key]} schemas={schemas} />
              <ToChoose
                names={withdrawnIn(field, values[field.key], schemas)}
                label={named(field.labels)}
                onChoose={onChoose && (() => onChoose(field))}
              />
              {isCalculated(field) && <CalculatedFrom field={field} />}
              <Pending field={field} schemas={schemas} />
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
  if (field.type === "link" && leadsToPeople(field) && !field.masked) {
    return <PeopleValue {...{ field, value, schemas }} />;
  }
  if (field.type === "file") return <FilesShown {...{ field, value, schemas }} />;
  if (field.type !== "object") {
    return (
      <span className="pre">
        <MarkedText {...{ field, value, schemas }} />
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
                    {cell === undefined ? (
                      "–"
                    ) : (
                      <WithMark field={column} value={cell} schemas={schemas}>
                        {column.format === "mermaid" ? (
                          <FieldText field={column} value={cell} schemas={schemas} />
                        ) : (
                          valueText(column, cell, schemas)
                        )}
                      </WithMark>
                    )}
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
