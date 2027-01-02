/** What a preset can fill, and its values as people read them. */
import type { Country } from "../../api/types/Country.ts";
import type { Field } from "../../api/types/Field.ts";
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
import { isCalculated } from "../schemas/formula/pieces.ts";
import { leadsToPeople, TEAM } from "../schemas/people.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, isObject, type Values, valueText } from "../schemas/values.ts";
import { keyOptions } from "../schemas/valueTree.ts";

export interface Fillable {
  objects: PresetObject[];
  lists: ValueList[];
  countries: Country[];
  schemas: ExtendedSchema[];
}

/**
 * The properties that the tenant added there. A group cannot be filled, nor a file or a link to a
 * record: a preset goes to environments where it is not.
 */
export const propertiesIn = (target: string, { schemas }: Fillable) =>
  activeOnly(fieldsOf(target, schemas))
    .filter(({ type }) => type !== "object" && type !== "file")
    .filter((field) => !isCalculated(field))
    .filter((field) => field.type !== "link" || leadsToPeople(field))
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

/** What a field holds, as its sources tell it. */
export type Slot = Pick<PresetSource, "kind" | "list" | "multiple">;

/** `null` for what nothing can be copied to. */
export function slotOf({ type, target, list, multiple }: Field): Slot | null {
  if (type === "object" || type === "file") return null;
  const kind = type === "link" ? (target === TEAM ? "team" : "person") : type;
  return { kind, list, multiple };
}

/** One of them can be among several. */
const takesOne = ({ kind, multiple }: Slot) => multiple && (kind === "person" || kind === "team");

/** Where a field can be copied from. `current` stays, even withdrawn. */
export const sourcesFor = (object: PresetObject, slot: Slot, current?: string) =>
  object.sources.filter(
    (source) =>
      source.key === current ||
      (!source.archived &&
        // The choices of the program only mean something where they are.
        source.kind !== "choice" &&
        source.kind === slot.kind &&
        source.list === slot.list &&
        (source.multiple === slot.multiple || takesOne(slot))),
  );

/** « Compte › Groupe › Nom ». */
export const sourceName = ({ from, labels }: PresetSource) =>
  [...from, labels].map(named).join(" › ");

/** The history also has those of a time when a field only had its value. */
const fillOf = (raw: JsonValue | PresetFill): PresetFill =>
  isObject(raw) && "mode" in raw ? (raw as PresetFill) : { mode: "constant", value: raw };

/** What fills these fields: constants, and sources apart. */
export function partsOf(fills: Fills): {
  constants: Values;
  sources: Record<string, string>;
} {
  const constants: Values = {};
  const sources: Record<string, string> = {};
  for (const [key, fill] of Object.entries(fills)) {
    if (fill?.mode === "copy") sources[key] = fill.source;
    else if (fill?.mode === "constant") constants[key] = fill.value;
  }
  return { constants, sources };
}

const fillText = (
  raw: JsonValue | PresetFill,
  object: PresetObject | undefined,
  constant: (value: JsonValue) => string,
) => {
  const fill = fillOf(raw);
  if (fill.mode === "constant") return constant(fill.value);
  // Only the actions of workflows have the other ones.
  if (fill.mode !== "copy") return "";
  const source = object?.sources.find(({ key }) => key === fill.source);
  return source ? sourceName(source) : fill.source;
};

/** « Pays : France ». */
export function fieldLines(object: PresetObject, values: Values | Fills, fillable: Fillable): string[] {
  return object.fields.flatMap((field) => {
    const value = values[field.key];
    if (value === undefined || value === null) return [];
    const text = fillText(value, object, (constant) => fieldText(field, constant, fillable));
    return [ownName(field.names) + t.common.colon + text];
  });
}

export function propertyLines(target: string, values: Values | Fills, { objects, schemas }: Fillable): string[] {
  const object = objects.find((one) => one.target === target);
  return fieldsOf(target, schemas).flatMap((field) => {
    const value = values[field.key];
    if (value === undefined || value === null) return [];
    const text = fillText(value, object, (constant) => valueText(field, constant, schemas));
    return [named(field.labels) + t.common.colon + text];
  });
}

export const linesOf = ({ fields, extended }: Preset, object: PresetObject, fillable: Fillable) => [
  ...fieldLines(object, fields, fillable),
  ...propertyLines(object.target, extended, fillable),
];
