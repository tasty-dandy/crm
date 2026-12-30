/** What a preset can fill, and its values as people read them. */
import type { Country } from "../../api/types/Country.ts";
import type { Preset } from "../../api/types/Preset.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { PresetField } from "../../api/types/PresetField.ts";
import type { PresetObject } from "../../api/types/PresetObject.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { countryOptions } from "../../core/countryList.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { calendarDate } from "../../ui/format.ts";
import { fieldsOf } from "../records/kind.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, isObject, type Values, valueText } from "../schemas/values.ts";
import { keyOptions } from "../schemas/valueTree.ts";

export interface Fillable {
  objects: PresetObject[];
  lists: ValueList[];
  countries: Country[];
  schemas: ExtendedSchema[];
}

/** The properties that the tenant added there. A group cannot be filled. */
export const propertiesIn = (target: string, { schemas }: Fillable) =>
  activeOnly(fieldsOf(target, schemas))
    .filter(({ type }) => type !== "object")
    // Nothing has to be filled.
    .map((field) => ({ ...field, required: false }));

/** What a field can have, if it has to be chosen. `current` stays, even withdrawn. */
export function optionsOf(field: PresetField, current: string, { lists, countries }: Fillable) {
  const all = () => {
    switch (field.kind) {
      case "boolean":
        return [
          { value: "true", label: t.common.yes },
          { value: "false", label: t.common.no },
        ];
      case "choice":
        return field.choices.map(({ key, names }) => ({ value: key, label: ownName(names) }));
      case "country":
        return countryOptions(countries, current).filter(({ value }) => value);
      case "list":
        return keyOptions(lists.find(({ key }) => key === field.list)?.values ?? [], current);
      default:
        return null;
    }
  };
  const options = all();
  return options && [{ value: "", label: t.common.notFilled }, ...options];
}

function fieldText(field: PresetField, value: JsonValue, fillable: Fillable): string {
  const text = String(value);
  const chosen = optionsOf(field, text, fillable)?.find((option) => option.value === text);
  if (chosen) return chosen.label;
  if (field.kind === "date") return calendarDate(text);
  return typeof value === "number" ? number(value) : text;
}

/** The ways to fill a field. */
export const MODES: PresetFill["mode"][] = ["constant"];

type Fills = Preset["fields"];

export const constants = (values: Values): Fills =>
  Object.fromEntries(
    Object.entries(values).map(([key, value]) => [key, { mode: "constant", value: value! }]),
  );

/** The history also has those of a time when a field only had its value. */
export const constantsIn = (fills: Values | Fills): Values =>
  Object.fromEntries(
    Object.entries(fills).map(([key, fill]) => [
      key,
      isObject(fill) && fill.mode === "constant" ? fill.value : (fill as JsonValue),
    ]),
  );

/** « Pays : France ». */
export function fieldLines(object: PresetObject, values: Values, fillable: Fillable): string[] {
  return object.fields.flatMap((field) => {
    const value = values[field.key];
    if (value === undefined || value === null) return [];
    return [ownName(field.names) + t.common.colon + fieldText(field, value, fillable)];
  });
}

export function propertyLines(target: string, values: Values, { schemas }: Fillable): string[] {
  return fieldsOf(target, schemas).flatMap((field) => {
    const value = values[field.key];
    if (value === undefined || value === null) return [];
    return [named(field.labels) + t.common.colon + valueText(field, value, schemas)];
  });
}

export const linesOf = ({ fields, extended }: Preset, object: PresetObject, fillable: Fillable) => [
  ...fieldLines(object, constantsIn(fields), fillable),
  ...propertyLines(object.target, constantsIn(extended), fillable),
];
