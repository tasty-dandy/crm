import type { Field } from "../../../api/types/Field.ts";
import type { FieldInput } from "../../../api/types/FieldInput.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { listKeyFor } from "../keys.ts";
import { useLists, useOwnModules } from "../queries.ts";
import { formatOptions } from "../types.ts";
import { nameValues, renamed } from "./Grid.tsx";
import { type LinkGuards, NO_GUARDS } from "./linkGuards.ts";
import { objectsOf, type Scope } from "./model.ts";
import { englishName, keyOf, namesToSend } from "./naming.ts";
import { listsFor, reachOf } from "./needs.ts";
import { useObject } from "./scope.ts";

/** What a field holds, while it is chosen: its type, with its list or its object. */
export interface KindDraft extends Pick<Field, "type" | "format" | "multiple">, LinkGuards {
  /** Key of a list, or `NEW_LIST`. Empty until someone chooses. */
  list: string;
  listLabels: Labels;
  tree: boolean;
  /** The object that a link leads to. Empty until someone chooses. */
  target: string;
}

export const kindOf = ({ type, format, multiple, list, target, guard, search_guard }: Field): KindDraft => ({
  type,
  format,
  multiple,
  list: list ?? "",
  listLabels: {},
  tree: false,
  target: target ?? "",
  guard,
  search_guard,
});

/** How the values are typed and shown, when the type leaves a choice. */
export function formatProperties({ type, format }: KindDraft, readOnly: boolean): Property[] {
  const choices = formatOptions(type);
  if (choices.length === 0) return [];
  return [
    {
      key: "format",
      label: t.schemas.format,
      group: "general",
      type: "choice",
      choices,
      required: true,
      readOnly,
      ...(format && { help: t.schemas.formatHelp[format] }),
    },
  ];
}

/** Not the key of a list. */
const NEW_LIST = "+";
/** Of its names and its key, in the words of the server. */
const LIST_LABELS = "new_list.labels.";
const LIST_KEY = "new_list.key";

const ONE = "one";
export const SEVERAL = "several";
export const answersOf = (multiple: boolean) => (multiple ? SEVERAL : ONE);

/** One value of a list, or several. */
export const answersProperty = (readOnly: boolean): Property => ({
  key: "multiple",
  label: t.objects.answers,
  group: "general",
  type: "segmented",
  choices: [
    { value: ONE, label: t.objects.oneAnswer },
    { value: SEVERAL, label: t.objects.severalAnswers },
  ],
  required: true,
  readOnly,
  help: t.objects.answersHelp,
});

interface Options<Draft extends KindDraft> {
  /** The one that has the field. */
  table: StructureTable;
  draft: Draft;
  change: (changes: Partial<KindDraft>) => void;
  locked: boolean;
  /** Leaves for what the module needs, to come back to the field. */
  onModules: () => void;
}

/** What to choose with the type: a list for one of its values, an object for a link. */
export function useKind<Draft extends KindDraft>({
  table,
  draft,
  change,
  locked,
  onModules,
}: Options<Draft>) {
  const { tenant } = useTenant();
  const { scope, pick } = useObject();
  const lists = useLists().data ?? [];
  const modules = useOwnModules().data ?? [];
  const own = modules.some(({ key }) => key === table.block);
  const newList = draft.type === "list" && draft.list === NEW_LIST;
  const listKey = keyOf(draft.listLabels, lists.map((list) => list.key), listKeyFor);
  const common = { group: "general", required: true, readOnly: locked } as const;

  /** The guards were about the former object. */
  const turnTo = (target: string) =>
    change({ target, ...(target !== draft.target && NO_GUARDS) });
  function targetProperty(): Property {
    const targets = targetsOf(scope, modules, table.block);
    return {
      ...common,
      key: "target",
      label: t.links.to,
      type: "choice",
      choices: targets,
      ...(!locked && {
        action: {
          label: t.links.pick,
          onClick: () =>
            pick({
              targets: targets.map(({ value }) => value),
              onPick: turnTo,
            }),
        },
      }),
    };
  }
  /** Those of the CRM reach nothing else. */
  function modulesProperty(): Property {
    return {
      key: "modules",
      label: t.modules.needs,
      group: "general",
      type: "text",
      readOnly: true,
      help: t.links.missing,
      action: { label: t.links.chooseModules, onClick: onModules },
    };
  }
  function listProperties(): Property[] {
    return [
      {
        ...common,
        key: "list",
        label: t.objects.kinds.value,
        type: "choice",
        ...(own && !locked && { help: t.modules.listsHelp }),
        choices: [
          ...listsFor(lists, modules, table.block).map(({ key, labels }) => ({
            value: key,
            label: named(labels),
          })),
          { value: NEW_LIST, label: `＋ ${t.objects.newList}` },
        ],
      },
      ...(newList
        ? [
            {
              ...common,
              key: LIST_LABELS + languagesOf(tenant)[0],
              label: t.objects.listName,
              type: "text",
              help: t.objects.listExample,
            } as const,
            ...englishName(tenant, locked, LIST_LABELS, t.objects.englishListName),
            {
              ...common,
              key: LIST_KEY,
              label: t.objects.listKey,
              type: "text",
              readOnly: true,
            } as const,
            {
              ...common,
              key: "tree",
              label: t.objects.tree,
              type: "boolean",
              help: t.objects.treeHelp,
            } as const,
          ]
        : []),
      answersProperty(locked),
    ];
  }

  const properties =
    draft.type === "list"
      ? listProperties()
      : draft.type === "link"
        ? [targetProperty(), ...(own && !locked ? [modulesProperty()] : [])]
        : [];
  const values: Record<string, Value> = {
    list: draft.list || null,
    target: draft.target || null,
    modules: (modules.find(({ key }) => key === table.block)?.needs ?? [])
      .map((key) => moduleName(scope, modules, key))
      .join(", "),
    ...nameValues(draft.listLabels, LIST_LABELS),
    [LIST_KEY]: listKey,
    tree: draft.tree,
    multiple: draft.type === "list" ? answersOf(draft.multiple) : draft.multiple,
  };
  return {
    newList,
    properties,
    values,
    /** Whether this property is one of those. */
    onChange(key: string, value: Value): boolean {
      const listLabels = renamed(draft.listLabels, key, value, LIST_LABELS);
      if (listLabels) change({ listLabels });
      else if (key === "multiple") change({ multiple: value === true || value === SEVERAL });
      else if (key === "tree") change({ tree: value === true });
      else if (key === "list") change({ list: String(value ?? "") });
      else if (key === "target") {
        // Nothing is left to choose in the diagram.
        pick(null);
        turnTo(String(value ?? ""));
      }
      else return false;
      return true;
    },
    /** For the server. */
    sent({ type, list, listLabels, tree, target, guard, search_guard }: KindDraft) {
      return {
        type,
        target: type === "link" ? target || null : null,
        ...(type === "link" ? { guard, search_guard } : NO_GUARDS),
        list: type === "list" && !newList ? list || null : null,
        new_list: newList
          ? {
              ...(listKey && { key: listKey }),
              labels: namesToSend(tenant, listLabels, LIST_LABELS),
              tree,
            }
          : null,
      } satisfies Partial<FieldInput>;
    },
  };
}

function moduleName({ structure }: Scope, modules: OwnModule[], key: string) {
  const block = structure.blocks.find((one) => one.key === key);
  const own = modules.find((one) => one.key === key);
  return block ? ownName(block.names) : own ? named(own.labels) : key;
}

/** The objects that a field of a module can lead to, by module: those that it needs come first. */
function targetsOf(scope: Scope, modules: OwnModule[], module: string) {
  const { structure } = scope;
  return reachOf(modules, module).flatMap((key) =>
    objectsOf(structure)
      .filter(({ block, target }) => block === key && target)
      .map(({ target, one }) => ({ value: target!, label: ownName(one), group: moduleName(scope, modules, key) })),
  );
}
