import type { ExtendedOwnRecord } from "../../api/types/ExtendedOwnRecord.ts";
import type { OwnObject } from "../../api/types/OwnObject.ts";
import type { OwnRecord } from "../../api/types/OwnRecord.ts";
import { culture, t } from "../../i18n/index.ts";
import { columnNames, named } from "../../i18n/names.ts";
import { colorOf } from "../../ui/tiles.tsx";
import type { AnyRecord, RecordKind } from "../records/kind.ts";
import { ownObjectName, ownTableName } from "../schemas/keys.ts";

const FIELDS = ["name", "assigned_user_id"] as const;
export type OwnField = (typeof FIELDS)[number];
export type OwnKind = RecordKind<OwnField>;

export type OwnDetail = OwnRecord & AnyRecord & Pick<ExtendedOwnRecord, "delivered">;

/** An object that the tenant made, for what all types of record share. */
export function kindOf(object: OwnObject): OwnKind {
  const { module, key, plurals } = object;
  const name = ownObjectName(object);
  return {
    name,
    one: name,
    path: ["fiches", module, key].join("/"),
    icon: "box",
    color: colorOf(key),
    fields: FIELDS,
    // As those of an account.
    labels: columnNames("accounts", FIELDS),
    required: ["name"],
    made: {
      api: `records/${module}/${key}`,
      body: "record",
      table: ownTableName(object),
      title: named(plurals),
      module,
    },
    texts: t.own.kind,
  };
}

/** In the order of their names. */
export const kindsOf = (objects: OwnObject[]): OwnKind[] =>
  objects.map(kindOf).toSorted((a, b) => a.made!.title.localeCompare(b.made!.title, culture));
