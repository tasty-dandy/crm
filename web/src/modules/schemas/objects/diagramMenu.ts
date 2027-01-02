/**
 * What the right button offers in the diagram. The server tells what can be done, in which order
 * and why something cannot: here is only what each action opens.
 */
import { type ReactNode, useContext } from "react";
import { useNavigate } from "react-router";
import type { Action } from "../../../api/types/Action.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import { lookOf } from "../../../core/events.ts";
import { Modules } from "../../../core/module.ts";
import { useTenant } from "../../../core/tenant.ts";
import type { DiagramMenu, MenuItem, Selection } from "../../../diagram/index.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf, textOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Reason } from "../../../i18n/words.ts";
import { ownTableName } from "../keys.ts";
import { useOwnObjects, useSchemaChange } from "../queries.ts";
import { useFieldLock, useListLocks } from "./Grid.tsx";
import { useElsewhere } from "./ListGrid.tsx";
import { addedField, nativeFields, tableOf } from "./model.ts";
import { useModuleLock } from "./ModuleGrid.tsx";
import { pathTo, pathToNewObject, type Place } from "./place.ts";
import { useModuleActions } from "./queries.ts";
import { type Arrival, useObject } from "./scope.ts";

type Told = Action<ModuleAction>;
/** What each action does. Nothing for one that is not done from here. */
type Doing = Partial<Record<ModuleAction, (action: Told) => void>>;

/** Refusals that the screen explains better: it knows where the settings are changed. */
const LOCKS = ["missing_permission", "settings_locked", "only_in_copy"];

export function useDiagramMenu() {
  const { path, perform } = useTenant();
  const { scope, open } = useObject();
  const navigate = useNavigate();
  const screens = useContext(Modules);
  const objects = useOwnObjects().data;
  const fieldLock = useFieldLock();
  const elsewhere = useElsewhere();
  const listLocks = useListLocks();
  const moduleLock = useModuleLock();
  const { main } = scope;
  const { data: actions, error } = useModuleActions(main.block);

  const archive = useSchemaChange(({ action, url }: { action: Told; url: string; place: Place }) =>
    perform(action, "POST", `${url}/archive`),
  );
  /** The grid asks to confirm, as its own button does. */
  const remove = (place: Place) => () => {
    const state: Arrival = { deleting: true };
    void navigate(path(pathTo(main.object, place)), { state });
  };

  /** `own`: it is one of the tenant, or is for what it makes. */
  function whyNot({ key, off }: Told, place: Place | null, own: boolean): ReactNode {
    if (LOCKS.includes(off!.reason)) {
      const ofLists = elsewhere ? t.objects.changeInCopy : own ? listLocks.own : listLocks.native;
      const isList = place && "table" in place && tableOf(scope, place.table)?.kind === "list";
      const lock =
        isList || key === "add_list"
          ? ofLists
          : place?.kind === "field" || key === "add_field" || key === "add_duplicate_rule"
            ? fieldLock
            : moduleLock?.why;
      if (lock) return lock;
    }
    return textOf(off as Reason) ?? t.common.unexpected;
  }

  function menu(
    title: string,
    told: Told[] | undefined,
    doing: Doing,
    place: Place | null,
    own = true,
  ): DiagramMenu {
    if (!actions) return { title, items: [], note: error ? messageOf(error) : t.common.loading };
    const shown = (told ?? []).filter(({ key }) => doing[key]);
    const items = shown
      .filter(({ off }) => !off)
      .map(
        (action): MenuItem => ({
          key: action.key,
          label: ownName(action.names),
          ...(action.key === "delete" && { danger: true }),
          onSelect: () => doing[action.key]!(action),
        }),
      );
    const off = shown.filter((action) => action.off);
    // The background says it only when nothing is left. For the rest, what cannot be undone comes last.
    const refused = place ? off.at(-1) : items.length === 0 ? off[0] : undefined;
    return { title, items, ...(refused && { note: whyNot(refused, place, own) }) };
  }

  const ofBackground = () =>
    menu(
      t.objects.menu.background,
      actions?.module,
      {
        add_table: () => void navigate(path(pathToNewObject(main.block))),
        ...(main.kind === "object" &&
          main.target && { add_linked_table: () => open({ kind: "newTable" }) }),
        add_list: () => open({ kind: "newList" }),
      },
      null,
    );

  /** Where its records are listed, if a screen does. */
  function listOf(key: string, object: string) {
    const own = objects?.find((one) => ownTableName(one) === key);
    return own ? `fiches/${own.module}/${own.key}` : lookOf(object, screens).list;
  }

  function ofTable(key: string): DiagramMenu {
    const table = tableOf(scope, key);
    // Deleted while its menu is open.
    if (!table) return { title: "", items: [] };
    const place: Place = { kind: "table", table: key };
    const list = listOf(key, table.object);
    const doing: Doing = {
      ...(list && { see_records: () => void navigate(path(list)) }),
      add_field: () => open({ kind: "newField", table: key, group: null }),
      // The grid of a new one links it to the object of the diagram.
      ...(key === main.key && {
        add_linked_table: () => open({ kind: "newTable" }),
        add_reference: () => open({ kind: "newReference" }),
      }),
      add_specialization: () =>
        open(key === main.key ? { kind: "newSpecialization" } : { kind: "newRowSpecialization", table: key }),
      add_duplicate_rule: () => open({ kind: "newRule", table: key }),
      add_values: () => open({ kind: "newValue", table: key, parent: null }),
      delete: remove(place),
    };
    const own = table.kind !== "list" || scope.ownLists.some((one) => one.key === key);
    return menu(ownName(table.names), actions?.tables[key], doing, place, own);
  }

  function ofField(key: string, id: string): DiagramMenu {
    const table = tableOf(scope, key);
    if (!table) return { title: "", items: [] };
    const place: Place = { kind: "field", table: key, field: id };
    const added = addedField(scope, table, id);
    if (!added) {
      const native = nativeFields(scope, table).find(({ field }) => field.key === id);
      const title = native ? ownName(native.field.names) : id;
      return menu(title, actions?.supplied_field, { delete: remove(place) }, place);
    }
    const { field } = added;
    const url = `/schemas/${field.schema_id}/fields/${field.id}`;
    const doing: Doing = {
      // Only told for a group.
      add_field: () => open({ kind: "newField", table: key, group: id }),
      // Its grid has the button, beside the number that comes next.
      advance_counter: () => open(place),
      // Its grid tells that it is archived, and how to have it back.
      archive: (action) => archive.mutate({ action, url, place }, { onSuccess: () => open(place) }),
      delete: remove(place),
    };
    return menu(named(field.labels), actions?.fields[id], doing, place);
  }

  return {
    error: archive.error,
    menuOf: (target: Selection | null) =>
      target === null || (target.kind === "link" && !actions?.tables[target.link])
        ? ofBackground()
        : target.kind === "link"
          ? // What holds something, e.g. between contacts and accounts.
            ofTable(target.link)
        : target.kind === "table"
          ? ofTable(target.table)
          : ofField(target.table, target.field),
  };
}
