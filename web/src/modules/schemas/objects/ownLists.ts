/** The lists of values that the tenant made, and where its fields lead, in the structure of the CRM. */
import type { Field } from "../../../api/types/Field.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { Names } from "../../../api/types/Names.ts";
import type { NativeField } from "../../../api/types/NativeField.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { ExtendedSchema } from "../schema.ts";
import { activeOnly } from "../values.ts";

/** The keys of the others start with the name of their module, then a dot. */
export const isOwn = ({ kind, key }: StructureTable) => kind === "list" && !key.includes(".");

/** Those of the tenant are not all translated. */
function namesOf(labels: Labels): Names {
  const name = named(labels);
  return { fr: name, en: name, es: name, de: name, it: name, ...labels };
}

const nameOf = (name: string): Names => ({ fr: name, en: name, es: name, de: name, it: name });

function tableOf({ key, labels, tree }: ValueList): StructureTable {
  const field = (key: string, name: string, required: boolean): NativeField => ({
    key,
    names: nameOf(name),
    kind: "text",
    required,
    target: null,
  });
  return {
    key,
    kind: "list",
    block: "",
    object: "list_value",
    names: namesOf(labels),
    one: nameOf(t.objects.oneValue),
    // Every member can.
    read: "",
    target: null,
    values: { path: `/schemas/lists/${key}/values`, tree },
    fields: [
      field("labels", t.common.name, true),
      ...(tree ? [field("parent_id", t.objects.partOf, false)] : []),
    ],
  };
}

/** The structure with these lists, and what leads from the added fields to lists and objects. */
export function withOwnLists(
  structure: Structure,
  schemas: ExtendedSchema[],
  own: ValueList[],
): Structure {
  /** The table that a field leads to, if it leads to one that is known. */
  const led = ({ list, target }: Field) =>
    list ??
    structure.tables.find((table) => table.kind === "object" && target && table.target === target)
      ?.key;
  return {
    ...structure,
    tables: [...structure.tables, ...own.map(tableOf)],
    links: [
      ...structure.links,
      ...structure.tables.flatMap(({ key, kind, target }) =>
        leadingFields(
          schemas,
          schemas.find((schema) => target && schema.target === target),
        ).flatMap((field) => {
          const to = led(field);
          if (!to) return [];
          return {
            key: field.id,
            kind: "column" as const,
            // What a link holds is drawn in the table that it starts from.
            from:
              (kind === "relation" && structure.links.find((link) => link.key === key)?.from) ||
              key,
            to,
            field: field.root,
            required: field.required,
          };
        }),
      ),
    ],
  };
}

/** The fields with a list or a link, however deep, and the one of the table that they are in. */
function leadingFields(
  schemas: ExtendedSchema[],
  schema: ExtendedSchema | undefined,
  root?: string,
): (Field & { root: string })[] {
  return activeOnly(schema?.fields ?? []).flatMap((field) => {
    const within = root ?? field.id;
    if (field.type === "list" || field.type === "link") return [{ ...field, root: within }];
    if (field.type !== "object") return [];
    return leadingFields(schemas, schemas.find(({ id }) => id === field.nested_schema_id), within);
  });
}
