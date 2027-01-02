/** Where each kind of setting of « Modules » is shown, for the lists of what changed. */
import type { BusinessEvent } from "../../api/types/BusinessEvent.ts";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { OwnObject } from "../../api/types/OwnObject.ts";
import type { Structure } from "../../api/types/Structure.ts";
import type { StructureTable } from "../../api/types/StructureTable.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import type { ObjectLook, SettingPlace } from "../../core/module.ts";
import { eventPath, EVENTS } from "../events/address.ts";
import { ownObjectName } from "./keys.ts";
import { objectsOf } from "./objects/model.ts";
import { type Place, pathTo, pathToModule } from "./objects/place.ts";
import type { ExtendedSchema } from "./schema.ts";

interface Known {
  /** Not known yet: nothing leads anywhere. */
  structure: Structure | undefined;
  schemas: ExtendedSchema[];
  tables: LinkedTable[];
  lists: ValueList[];
  modules: OwnModule[];
  objects: OwnObject[];
  events: BusinessEvent[];
}

type Address = NonNullable<ObjectLook["at"]>;

/** By name of the setting on the server. What is archived has no page: nothing leads to it. */
export function settingAddresses({
  structure,
  schemas,
  tables,
  lists,
  modules,
  objects,
  events,
}: Known): Record<string, Address> {
  if (!structure) return {};
  const first = objectsOf(structure)[0]?.object;

  const ofObject = (name: string | undefined, place?: Place) =>
    objectsOf(structure).some(({ object }) => object === name) ? pathTo(name!, place) : undefined;

  const ofTarget = (target: string | null | undefined, field?: string) =>
    ofTable(structure!.tables.find((one) => target && one.target === target), field);

  /** A table, or one of its fields. */
  function ofTable(table: StructureTable | undefined, field?: string) {
    if (!table) return undefined;
    // What a link holds is drawn in the table that it starts from.
    const from =
      table.kind === "relation"
        ? structure!.links.find(({ key }) => key === table.key)?.from
        : table.key;
    const drawn = structure!.tables.find(({ key }) => key === from);
    if (!drawn) return undefined;
    return ofObject(
      drawn.object,
      field ? { kind: "field", table: drawn.key, field } : { kind: "table", table: drawn.key },
    );
  }

  /** The properties themselves, those of a group being where the group is. */
  function ofSchema(id: string | undefined, field?: string): string | undefined {
    const schema = schemas.find((one) => one.id === id);
    if (!schema) return undefined;
    const group = schemas.find(({ fields }) => fields.some((one) => one.nested_schema_id === id));
    if (group) return ofSchema(group.id, field);
    const event = events.find((one) => one.schema_id === id);
    if (event) {
      return field ? pathTo(EVENTS, { kind: "field", table: event.id, field }) : eventPath(event.id);
    }
    return ofTarget(schema.target, field);
  }

  /** Beside an object that uses it, or beside any other. */
  function ofList(list: string | undefined, value?: string) {
    if (!list || !lists.some(({ key, own }) => own && key === list)) return undefined;
    const user = schemas.find(({ fields }) => fields.some((field) => field.list === list));
    const target =
      user?.target && structure!.tables.find((one) => one.target === user.target);
    return ofObject(
      (target && target.object) || first,
      value ? { kind: "value", table: list, value } : { kind: "table", table: list },
    );
  }

  /** A field of the CRM. */
  const ofSupplied = ({ table_name, key }: SettingPlace) =>
    ofTable(structure.tables.find((one) => one.key === table_name), key ?? undefined);

  return {
    // One of its properties, or all of them.
    schema: ({ id }, owner) => {
      const its = (owner as { id?: string } | null)?.id;
      return its ? ofSchema(its, id) : ofSchema(id);
    },
    list: ({ key }) => ofList(key),
    list_value: ({ list, id }) => ofList(list, id),
    layout: ({ object }) => ofObject(object),
    module: ({ key }) =>
      key && modules.some((one) => one.key === key) ? pathToModule(key) : undefined,
    norm: ({ key }) => (key ? ofObject(first, { kind: "norm", norm: key }) : undefined),
    personal_field: ofSupplied,
    searchable_field: ofSupplied,
    // That of an archived object leads nowhere.
    duplicate_rule: ({ target, id }) => {
      const table = structure.tables.find((one) => target && one.target === target);
      if (!table || !id) return undefined;
      return ofObject(table.object, { kind: "rule", table: table.key, rule: id });
    },
    refusal_rule: ({ object, id }) =>
      id ? ofObject(object, { kind: "refusal", refusal: id }) : undefined,
    object: ({ module, key }) =>
      module && key ? ofObject(ownObjectName({ module, key })) : undefined,
    reference_record: ({ id, object_id }) => {
      const its = objects.find((one) => one.id === object_id);
      return its && id
        ? ofObject(ownObjectName(its), { kind: "reference", reference: id })
        : undefined;
    },
    linked_table: ({ module, object, key }) =>
      ofTarget(
        tables.find((one) => one.module === module && one.object === object && one.key === key)
          ?.table,
      ),
  };
}
