import type { StructureTable } from "../../api/types/StructureTable.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Group } from "../../property-grid/index.ts";
import { isElsewhere } from "../schemas/objects/model.ts";
import { useObject } from "../schemas/objects/scope.ts";
import { useRefusalRules } from "./queries.ts";

/** The rules that refuse an action on the records of an object, in its grid. */
export function useRefusalsGroup(table: StructureTable): Group[] {
  const { scope, open } = useObject();
  const { data } = useRefusalRules();
  // The rules are about a record as a whole.
  const has = table.kind === "object" && table.target !== null && !isElsewhere(scope, table);
  if (!has || !data) return [];
  const { rules, add } = data;
  const its = rules.filter(({ object }) => object === table.object);
  // Nothing to see, and nothing to do about it.
  if (its.length === 0 && add.off) return [];
  return [
    {
      key: "refusals",
      label: t.refusals.title,
      rows: {
        items: its.map(({ id, labels, action, action_names, guard, guard_labels, broken }) => ({
          key: id,
          label: named(labels),
          detail: broken
            ? t.refusals.toFix
            : t.refusals.when(
                action_names ? named(action_names) : action,
                guard_labels ? named(guard_labels) : guard,
              ),
        })),
        empty: t.refusals.none,
        onOpen: (refusal) => open({ kind: "refusal", refusal }),
        ...(!add.off && {
          add: { label: ownName(add.names), onClick: () => open({ kind: "newRefusal" }) },
        }),
      },
    },
  ];
}
