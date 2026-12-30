/** What a preset can fill, and its values as people read them. */
import type { Country } from "../../api/types/Country.ts";
import type { Preset } from "../../api/types/Preset.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { PresetField } from "../../api/types/PresetField.ts";
import type { PresetObject } from "../../api/types/PresetObject.ts";
import type { PresetSource } from "../../api/types/PresetSource.ts";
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

type Fills = Preset["fields"];

/** The fields that can have what each source has. */
const SOURCES: Record<PresetSource, PresetField["kind"]> = {
  "company.country": "country",
  "company.name": "text",
};

/** Where a field can be copied from. */
export const sourcesFor = (kind: string) =>
  (Object.keys(SOURCES) as PresetSource[]).filter((source) => SOURCES[source] === kind);

/** The history also has those of a time when a field only had its value. */
const fillOf = (raw: JsonValue | PresetFill): PresetFill =>
  isObject(raw) && "mode" in raw ? (raw as PresetFill) : { mode: "constant", value: raw };

/** What fills these fields: constants, and sources apart. */
export function partsOf(fills: Fills): {
  constants: Values;
  sources: Record<string, PresetSource>;
} {
  const constants: Values = {};
  const sources: Record<string, PresetSource> = {};
  for (const [key, fill] of Object.entries(fills)) {
    if (fill?.mode === "copy") sources[key] = fill.source;
    else if (fill) constants[key] = fill.value;
  }
  return { constants, sources };
}

const fillText = (raw: JsonValue | PresetFill, constant: (value: JsonValue) => string) => {
  const fill = fillOf(raw);
  return fill.mode === "copy" ? t.presets.sources[fill.source] : constant(fill.value);
};

/** « Pays : France ». */
export function fieldLines(object: PresetObject, values: Values | Fills, fillable: Fillable): string[] {
  return object.fields.flatMap((field) => {
    const value = values[field.key];
    if (value === undefined || value === null) return [];
    const text = fillText(value, (constant) => fieldText(field, constant, fillable));
    return [ownName(field.names) + t.common.colon + text];
  });
}

export function propertyLines(target: string, values: Values | Fills, { schemas }: Fillable): string[] {
  return fieldsOf(target, schemas).flatMap((field) => {
    const value = values[field.key];
    if (value === undefined || value === null) return [];
    const text = fillText(value, (constant) => valueText(field, constant, schemas));
    return [named(field.labels) + t.common.colon + text];
  });
}

export const linesOf = ({ fields, extended }: Preset, object: PresetObject, fillable: Fillable) => [
  ...fieldLines(object, fields, fillable),
  ...propertyLines(object.target, extended, fillable),
];
