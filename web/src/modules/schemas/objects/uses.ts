/** What a module of the tenant uses of those that it needs. */
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { ExtendedSchema } from "../schema.ts";
import { objectsOf } from "./model.ts";
import type { StructureLink } from "../../../api/types/StructureLink.ts";
import { isOwn, withOwnLists } from "./ownLists.ts";
import { pathTo } from "./place.ts";

export interface Use {
  key: string;
  /** What it uses. */
  label: string;
  /** With what. */
  detail: string;
  to: string;
}

/** Each object within its reach, used or not, then the lists that its fields have. */
export function usesOf(
  known: Structure,
  schemas: ExtendedSchema[],
  lists: ValueList[],
  { key: module, needs }: Pick<OwnModule, "key" | "needs">,
): Use[] {
  const structure = withOwnLists(
    known,
    schemas,
    lists.filter(({ own }) => own),
  );
  const objects = objectsOf(structure).filter(({ block }) => needs.includes(block));
  const ours = structure.tables.filter(({ block }) => block === module);
  const ofObjects = objects.flatMap((object): Use[] => {
    const tables = ours.filter((table) => table.kind === "part" && table.object === object.object);
    const label = ownName(object.names);
    const all = [
      ...tables.map((table) => ({
        key: table.key,
        label,
        detail: t.linked.byTable(ownName(table.names)),
        to: pathTo(object.object, { kind: "table", table: table.key }),
      })),
      ...structure.links
        .filter(({ to }) => to === object.key)
        .flatMap((link) => byField(link, label)),
    ];
    return all.length > 0
      ? all
      : [{ key: object.key, label, detail: t.linked.nothing, to: pathTo(object.object) }];
  });
  const ofLists = structure.links.flatMap((link): Use[] => {
    const list = structure.tables.find(({ key, kind }) => key === link.to && kind === "list");
    if (!list) return [];
    const home = isOwn(list) ? lists.find(({ key }) => key === list.key)?.module : list.block;
    return home === module ? [] : byField(link, ownName(list.names));
  });
  return [...ofObjects, ...ofLists];

  /** With a field of the module, if it is one. */
  function byField(link: StructureLink, label: string): Use[] {
    const from = ours.find(({ key }) => key === link.from);
    const field = schemas.flatMap(({ fields }) => fields).find(({ id }) => id === link.key);
    if (!from || !field) return [];
    return [
      {
        key: link.key,
        label,
        detail: t.linked.byField(named(field.labels), ownName(from.one)),
        to: pathTo(from.object, { kind: "field", table: from.key, field: field.id }),
      },
    ];
  }
}
