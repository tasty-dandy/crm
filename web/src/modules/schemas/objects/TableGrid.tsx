import type { DuplicateRule } from "../../../api/types/DuplicateRule.ts";
import type { Names } from "../../../api/types/Names.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Group, Property } from "../../../property-grid/index.ts";
import { useTenant } from "../../../core/tenant.ts";
import { Button, LinkButton } from "../../../ui/controls.tsx";
import { useRefusalsGroup } from "../../refusals/useRefusalsGroup.ts";
import { useFillGroup } from "../../services/FillGroup.tsx";
import { useDuplicateRules, useOwnModules } from "../queries.ts";
import { Grid, useFieldLock } from "./Grid.tsx";
import {
  addedFields,
  addedType,
  isElsewhere,
  isMany,
  nativeFields,
  ownerOf,
  schemaOf,
  type Scope,
  tableOf,
} from "./model.ts";
import { pathTo, type Place } from "./place.ts";
import { TableActions } from "./TableActions.tsx";
import { useObject } from "./scope.ts";

/** « accounts » rather than « accounts.accounts ». */
export const shortKey = (key: string) => key.slice(key.indexOf(".") + 1);

/** One of the CRM, or one that the tenant made. */
export function useModuleName({ block }: StructureTable): string {
  const { structure } = useObject().scope;
  const own = useOwnModules().data?.find(({ key }) => key === block);
  const names: Names | undefined = structure.blocks.find(({ key }) => key === block)?.names;
  return names ? ownName(names) : own ? named(own.labels) : block;
}

/** Why the fields of a table cannot be changed here, if they cannot. */
export function useTableLock(table: StructureTable) {
  const { scope, event } = useObject();
  const lock = useFieldLock();
  if (event) return event.lock;
  return isElsewhere(scope, table) ? t.links.elsewhere : lock;
}

/** What leads to other tables, or comes from them. */
export function linksGroup(
  scope: Scope,
  table: StructureTable,
  open: (place: Place) => void,
): Group[] {
  const links = scope.links.filter(({ from, to }) => from === table.key || to === table.key);
  if (links.length === 0) return [];
  return [
    {
      key: "links",
      label: t.objects.links,
      rows: {
        items: links.map((link) => ({
          key: link.key,
          label: linkLabel(scope, table, link.from === table.key ? link.to : link.from, link.field),
          detail:
            link.kind === "specialization" || (link.from === table.key && !isMany(scope, link))
              ? t.objects.one : t.objects.manyShort,
        })),
        empty: "",
        onOpen: (link) => open({ kind: "link", link }),
      },
    },
  ];
}

/** A table of the CRM, and the fields added to it. */
export function TableGrid({ table }: { table: StructureTable }) {
  const { scope, arrival, open } = useObject();
  const extendable = table.target !== null;
  const { path } = useTenant();
  const tableLock = useTableLock(table);
  const elsewhere = isElsewhere(scope, table);
  const lock = (extendable || elsewhere) && tableLock;
  const owner = ownerOf(scope, table);
  const module = useModuleName(table);
  const readOnly = { readOnly: true, type: "text" } as const;
  const fill = useFillGroup(table);
  const rules = useDuplicateRules().data;
  const refusals = useRefusalsGroup(table);
  const properties: Property[] = [
    ...fill.properties,
    { key: "key", label: t.objects.key, group: "general", ...readOnly },
    { key: "standard", label: t.objects.standard, group: "general", ...readOnly },
    { key: "object", label: t.objects.object, group: "general", ...readOnly },
    { key: "module", label: t.objects.module, group: "general", ...readOnly },
    { key: "history", label: t.objects.history, group: "general", ...readOnly, type: "boolean" },
    { key: "native", label: t.objects.native, group: "fields", ...readOnly, type: "number" },
  ];
  if (extendable) {
    properties.push({
      ...readOnly,
      key: "added",
      label: t.objects.added,
      group: "fields",
      type: "number",
    });
  }
  return (
    <Grid
      subject={table.key}
      kind={table.kind === "part" ? t.objects.part : t.objects.table}
      title={ownName(table.names)}
      lock={lock}
      done={arrival.notice}
      groups={[
        { key: "general", label: t.objects.general },
        { key: "fields", label: t.objects.fields },
        ...linksGroup(scope, table, open),
        ...rulesGroup(rules, table, open),
        ...refusals,
        ...archivedGroup(scope, table, open),
        ...fill.groups,
      ]}
      properties={properties}
      values={{
        key: shortKey(table.key),
        standard: table.kind === "part" ? t.objects.part : t.objects.object,
        object: ownName((owner ?? table).one),
        module,
        // The server refuses a table whose changes are not kept.
        history: true,
        native: nativeFields(scope, table).length,
        added: addedFields(scope, table).length,
      }}
      actions={<TableActions table={table.key} />}
      footer={
        elsewhere && (
          <LinkButton to={path(pathTo(table.object))}>
            {t.objects.open(ownName(table.names))}
          </LinkButton>
        )
      }
    />
  );
}

/** The rules that refuse duplicates in a table, if there are any. */
export function rulesGroup(
  rules: DuplicateRule[] | undefined,
  table: StructureTable,
  open: (place: Place) => void,
): Group[] {
  const its = rules?.filter(({ target }) => target === table.target) ?? [];
  if (its.length === 0) return [];
  return [
    {
      key: "rules",
      label: t.duplicates.title,
      rows: {
        items: its.map(({ id, labels }) => ({ key: id, label: named(labels) })),
        empty: "",
        onOpen: (rule) => open({ kind: "rule", table: table.key, rule }),
      },
    },
  ];
}

/** The archived fields of a table, if there are any. */
export function archivedGroup(
  scope: Scope,
  table: StructureTable,
  open: (place: Place) => void,
): Group[] {
  const archived = schemaOf(scope, table)?.fields.filter((field) => field.archived_at) ?? [];
  if (archived.length === 0) return [];
  return [
    {
      key: "archived",
      label: t.objects.archivedFields,
      rows: {
        items: archived.map((field) => ({
          key: field.id,
          label: named(field.labels),
          detail: addedType(scope, field),
        })),
        empty: "",
        onOpen: (field: string) => open({ kind: "field", table: table.key, field }),
      },
    },
  ];
}

export function AddFieldButton({ table }: { table: StructureTable }) {
  const { open } = useObject();
  const locked = Boolean(useTableLock(table));
  return (
    <Button
      writes
      primary
      locked={locked}
      onClick={() => open({ kind: "newField", table: table.key, group: null })}
    >
      {t.objects.addField}
    </Button>
  );
}

/** The other table. A table linked to itself is told by the field that does it. */
function linkLabel(scope: Scope, table: StructureTable, other: string, field: string | null) {
  const own = other === table.key && table.fields.find(({ key }) => key === field);
  return ownName(own ? own.names : tableOf(scope, other)!.names);
}
