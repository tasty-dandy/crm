/** What the holes of a text can show of a record: what it says, and what it leads to. */
import type { InformationKind } from "../../api/types/InformationKind.ts";
import type { ServiceFieldType } from "../../api/types/ServiceFieldType.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import { named } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import { sourceKey } from "../workflows/actions.ts";
import type { Insertable } from "../workflows/Composer.tsx";

/** The others are written as texts. */
const typeOf = (kind: InformationKind): ServiceFieldType =>
  kind === "number" || kind === "date" ? kind : "text";

/** Of the record itself: neither its rows, nor what is made of several of its columns. */
const isOwn = (key: string) => key.startsWith("extended.") || !key.includes(".");

/** The server checks the same. */
export function insertablesOn(objects: WidgetObject[], object: string): Insertable[] {
  const of = (place: string, there: string, group: string): Insertable[] =>
    (objects.find((one) => one.object === there)?.information ?? [])
      .filter(({ key, kind, archived }) => !archived && kind !== "rows" && isOwn(key))
      .map(({ key, labels, kind }) => ({
        key: sourceKey(place, key),
        label: named(labels),
        group,
        type: typeOf(kind),
      }));
  const record = objects.find((one) => one.object === object);
  if (!record) return [];
  return [
    ...of("record", object, capital(named(record.one))),
    ...record.relations
      .filter(({ many, archived }) => !many && !archived)
      .flatMap(({ key, labels, to }) => of(`record.${key}`, to, named(labels))),
  ];
}
