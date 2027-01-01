/** What the right button offers in the diagram: the same as the grids, without going there first. */
import { type ReactNode, useContext } from "react";
import { useNavigate } from "react-router";
import { lookOf } from "../../../core/events.ts";
import { Modules } from "../../../core/module.ts";
import { useTenant } from "../../../core/tenant.ts";
import type { DiagramMenu, MenuItem, Selection } from "../../../diagram/index.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { ownObjectName, ownTableName } from "../keys.ts";
import { useLinkedTables, useOwnModules, useOwnObjects, useSchemaChange } from "../queries.ts";
import { useFieldLock, useListLocks } from "./Grid.tsx";
import { useElsewhere } from "./ListGrid.tsx";
import { addedField, isElsewhere, listUsers, nativeFields, tableOf } from "./model.ts";
import { useModuleLock } from "./ModuleGrid.tsx";
import { pathTo, pathToNewObject, type Place } from "./place.ts";
import { type Arrival, useObject } from "./scope.ts";

/** `used`: ids of the fields that have values. */
export function useDiagramMenu(used: string[]) {
  const { path, api, can } = useTenant();
  const { scope, open } = useObject();
  const navigate = useNavigate();
  const screens = useContext(Modules);
  const modules = useOwnModules().data;
  const objects = useOwnObjects().data;
  const linked = useLinkedTables().data;
  const fieldLock = useFieldLock();
  const elsewhere = useElsewhere();
  const listLocks = useListLocks();
  /** Whether it is one of the tenant, or of the CRM. */
  const listLockOf = (own: boolean) =>
    elsewhere ? t.objects.changeInCopy : own ? listLocks.own : listLocks.native;
  const moduleLock = useModuleLock();
  const { main } = scope;

  const archive = useSchemaChange(
    ({ url }: { url: string; place: Place }) => api("POST", `${url}/archive`),
  );
  /** The grid asks to confirm, as its own button does. */
  const remove = (place: Place): MenuItem => ({
    key: "delete",
    label: t.common.delete,
    danger: true,
    onSelect() {
      const state: Arrival = { deleting: true };
      void navigate(path(pathTo(main.object, place)), { state });
    },
  });
  /** One that can be deleted, unless something holds it. */
  const removable = (place: Place, lock: ReactNode) =>
    lock ? { note: lock } : { items: [remove(place)] };

  function ofBackground(): DiagramMenu {
    const title = t.objects.menu.background;
    const items: MenuItem[] = [];
    if (!moduleLock && modules?.some(({ key }) => key === main.block)) {
      items.push({
        key: "table",
        label: t.objects.menu.addTable,
        onSelect: () => void navigate(path(pathToNewObject(main.block))),
      });
    }
    if (!moduleLock && main.kind === "object" && main.target) {
      items.push({
        key: "linked",
        label: t.linked.addTable,
        onSelect: () => open({ kind: "newTable" }),
      });
    }
    // Whoever changes the fields makes their lists.
    const listLock = listLockOf(true);
    if (!listLock) {
      items.push({
        key: "list",
        label: t.objects.menu.addList,
        onSelect: () => open({ kind: "newList" }),
      });
    }
    return { title, items, ...(items.length === 0 && { note: moduleLock?.why ?? listLock }) };
  }

  function ofTable(key: string): DiagramMenu {
    const table = tableOf(scope, key)!;
    const title = ownName(table.names);
    const place: Place = { kind: "table", table: key };
    const object = objects?.find((one) => ownTableName(one) === key);
    const link = linked?.find((one) => one.table === key);
    const list = scope.ownLists.find((one) => one.key === key);
    const see = (to: string): MenuItem => ({
      key: "records",
      label: t.modules.seeRecords,
      onSelect: () => void navigate(path(to)),
    });
    const records: MenuItem[] = [];
    if (object) {
      if (can(`${ownObjectName(object)}.read`)) {
        records.push(see(`fiches/${object.module}/${object.key}`));
      }
    } else if (table.kind === "object" && can(table.read)) {
      const { list: address } = lookOf(table.object, screens);
      if (address) records.push(see(address));
    }
    const adds: MenuItem[] = [];
    if (table.target && !isElsewhere(scope, table) && !fieldLock) {
      adds.push({
        key: "field",
        label: t.objects.addField,
        onSelect: () => open({ kind: "newField", table: key, group: null }),
      });
    }
    if (key === main.key && main.kind === "object" && main.target && !moduleLock) {
      adds.push({
        key: "linked",
        label: t.linked.addTable,
        onSelect: () => open({ kind: "newTable" }),
      });
    }
    if (table.kind === "list" && !listLockOf(Boolean(list))) {
      adds.push({
        key: "values",
        label: t.objects.menu.addValues,
        onSelect: () => open({ kind: "newValue", table: key, parent: null }),
      });
    }
    const rest: { items?: MenuItem[]; note?: ReactNode } = isElsewhere(scope, table)
      ? { note: t.links.elsewhere }
      : object || link
        ? removable(place, moduleLock?.why)
        : list
          ? listUsers(scope, key).length > 0
            ? { note: t.objects.listStays(listUsers(scope, key).length) }
            : removable(place, listLockOf(true))
          : { note: t.objects.menu.supplied };
    return { title, ...rest, items: [...records, ...adds, ...(rest.items ?? [])] };
  }

  function ofField(key: string, id: string): DiagramMenu {
    const table = tableOf(scope, key)!;
    const added = addedField(scope, table, id);
    if (!added) {
      const native = nativeFields(scope, table).find(({ field }) => field.key === id);
      const title = native ? ownName(native.field.names) : id;
      return { title, items: [], note: t.objects.menu.supplied };
    }
    const { field } = added;
    const title = named(field.labels);
    const place: Place = { kind: "field", table: key, field: id };
    if (isElsewhere(scope, added.table)) return { title, items: [], note: t.links.elsewhere };
    if (!used.includes(id)) return { title, items: [], ...removable(place, fieldLock) };
    if (fieldLock) return { title, items: [], note: fieldLock };
    const url = `/schemas/${field.schema_id}/fields/${field.id}`;
    return {
      title,
      items: [
        {
          key: "archive",
          label: t.common.archive,
          // Its grid tells that it is archived, and how to have it back.
          onSelect: () => archive.mutate({ url, place }, { onSuccess: () => open(place) }),
        },
      ],
      note: t.objects.menu.fieldUsed,
    };
  }

  return {
    error: archive.error,
    menuOf: (target: Selection | null) =>
      target === null || target.kind === "link"
        ? ofBackground()
        : target.kind === "table"
          ? ofTable(target.table)
          : ofField(target.table, target.field),
  };
}
