/** The lists of values that the tenant made, in the structure of the CRM. */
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

/** The structure with these lists, and what leads from the added fields to every list. */
export function withOwnLists(
  structure: Structure,
  schemas: ExtendedSchema[],
  own: ValueList[],
): Structure {
  return {
    ...structure,
    tables: [...structure.tables, ...own.map(tableOf)],
    links: [
      ...structure.links,
      ...structure.tables.flatMap(({ key, kind, target }) =>
        listFields(schemas, schemas.find((schema) => target && schema.target === target)).map(
          ({ id, list, required, root }) => ({
            key: id,
            kind: "column" as const,
            // What a link holds is drawn in the table that it starts from.
            from:
              (kind === "relation" && structure.links.find((link) => link.key === key)?.from) ||
              key,
            to: list!,
            field: root,
            required,
          }),
        ),
      ),
    ],
  };
}

/** The fields with a list, however deep, and the one of the table that they are in. */
function listFields(
  schemas: ExtendedSchema[],
  schema: ExtendedSchema | undefined,
  root?: string,
): (Field & { root: string })[] {
  return activeOnly(schema?.fields ?? []).flatMap((field) => {
    const within = root ?? field.id;
    if (field.type === "list") return [{ ...field, root: within }];
    if (field.type !== "object") return [];
    return listFields(schemas, schemas.find(({ id }) => id === field.nested_schema_id), within);
  });
}
