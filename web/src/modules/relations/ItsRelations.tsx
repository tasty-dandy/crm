import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { itsTypesPath, NEW } from "./address.ts";
import { useRelationTypes } from "./queries.ts";

/** In « Modules »: the types of relation that one of them has. */
export function ItsRelations({ module }: { module: string }) {
  const { data, error } = useRelationTypes();
  const types = data?.types
    .filter((one) => one.module === module && one.archived_at === null)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Family
      id="relations"
      title={t.relations.title}
      intro={t.relations.intro}
      error={error}
      items={types?.map(({ id, labels, used, actions }) => ({
        key: id,
        label: named(labels),
        to: itsTypesPath(module, id),
        current: false,
        // One that is used is archived instead, from its window.
        deletable: !used && actions.some(({ key, off }) => key === "delete" && off === null),
      }))}
      all={{ label: t.relations.seeAll, to: itsTypesPath(module) }}
      add={
        // In the production too.
        data?.add.off === null && {
          label: t.relations.newType,
          to: itsTypesPath(module, NEW),
          current: false,
        }
      }
    />
  );
}
