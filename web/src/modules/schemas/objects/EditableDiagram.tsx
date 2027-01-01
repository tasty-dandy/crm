/** The diagram of an object, where fields are added and named in their place. */
import { useCallback, useMemo } from "react";
import { useNavigate } from "react-router";
import type { Action } from "../../../api/types/Action.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldInput } from "../../../api/types/FieldInput.ts";
import type { FieldUpdate } from "../../../api/types/FieldUpdate.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { LinkedTableUpdate } from "../../../api/types/LinkedTableUpdate.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { NameToTranslate } from "../../../api/types/NameToTranslate.ts";
import type { OwnObjectUpdate } from "../../../api/types/OwnObjectUpdate.ts";
import type { ProposedName } from "../../../api/types/ProposedName.ts";
import type { Schema } from "../../../api/types/Schema.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useTenant } from "../../../core/tenant.ts";
import {
  Diagram,
  type DiagramProps,
  type DiagramTable,
  type Selection,
} from "../../../diagram/index.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { ErrorNote } from "../../../ui/controls.tsx";
import { keyFor, ownTableName } from "../keys.ts";
import { useLinkedTables, useOwnObjects, useSchemaChange } from "../queries.ts";
import { newDraft } from "./FieldGrid.tsx";
import { useDiagramMenu } from "./diagramMenu.ts";
import { addedFields, schemaOf, tableOf } from "./model.ts";
import { namesToSend } from "./naming.ts";
import { pathTo, type Place } from "./place.ts";
import { pluralOf } from "./plurals.ts";
import { useModuleActions } from "./queries.ts";
import { type Arrival, useObject } from "./scope.ts";

/** A name that the tenant gave, and how it is changed. */
interface Given {
  labels: Labels;
  label: string;
  save: (labels: Labels, name: string) => Promise<unknown>;
}

type Told = Action<ModuleAction>;

/** One that can be done now. */
const possible = (told: Told[] | undefined, action: ModuleAction) =>
  told?.find(({ key, off }) => key === action && !off);

const lineOf = (table: string, field = "") => `${table} ${field}`;

/** In the language of reference, which is the one of the names here. */
export function EditableDiagram({
  tables,
  ...props
}: Omit<DiagramProps, "menuOf" | "onAdd" | "onRename">) {
  const { tenant, path, api, perform } = useTenant();
  const { scope } = useObject();
  const navigate = useNavigate();
  const objects = useOwnObjects().data;
  const linked = useLinkedTables().data;
  const actions = useModuleActions(scope.main.block).data;
  const [reference, ...others] = languagesOf(tenant);

  const given = useMemo(() => {
    const all = new Map<string, Given>();
    for (const table of scope.tables) {
      const update = possible(actions?.tables[table.key], "update");
      const list = scope.ownLists.find(({ key }) => key === table.key);
      const object = objects?.find((one) => ownTableName(one) === table.key);
      const link = linked?.find((one) => one.table === table.key);
      if (list && update) {
        all.set(lineOf(table.key), {
          labels: list.labels,
          label: t.common.name,
          save: (labels) => perform(update, "PUT", `/schemas/lists/${list.key}`, { labels }),
        });
      }
      if (object && update) {
        all.set(lineOf(table.key), {
          labels: object.labels,
          label: t.objects.singularName,
          save(labels, name) {
            // The one that is there was that of the other name.
            const plural = pluralOf(name, reference) || name;
            const plurals = { ...object.plurals, [reference]: plural };
            const input: OwnObjectUpdate = { labels, plurals };
            return perform(update, "PUT", `/schemas/modules/${object.module}/objects/${object.key}`, input);
          },
        });
      }
      if (link && update) {
        all.set(lineOf(table.key), {
          labels: link.labels,
          label: t.common.name,
          save(labels) {
            const { module, object, key, guard } = link;
            const input: LinkedTableUpdate = { labels, guard };
            return perform(update, "PUT", `/schemas/modules/${module}/linked_tables/${object}/${key}`, input);
          },
        });
      }
      for (const field of addedFields(scope, table)) {
        const change = possible(actions?.fields[field.id], "update");
        if (!change) continue;
        all.set(lineOf(table.key, field.id), {
          labels: field.labels,
          label: t.common.name,
          save(labels) {
            const { required, multiple, norm, minimum, maximum, guard, search_guard } = field;
            const input: FieldUpdate = {
              labels,
              required,
              multiple,
              norm,
              minimum,
              maximum,
              guard,
              search_guard,
              position: field.position,
            };
            return perform(change, "PUT", `/schemas/${field.schema_id}/fields/${field.id}`, input);
          },
        });
      }
    }
    return all;
  }, [scope, objects, linked, actions, reference, perform]);

  const shown = useMemo(
    () =>
      tables.map((one): DiagramTable => {
        const table = tableOf(scope, one.key);
        const renaming = (field?: string) => {
          const found = given.get(lineOf(one.key, field));
          const name = found && (found.labels[reference] ?? named(found.labels));
          return found && { renaming: { name: name!, label: found.label } };
        };
        const adds = table?.target && possible(actions?.tables[one.key], "add_field");
        return {
          ...one,
          ...renaming(),
          ...(adds && { adding: t.objects.addFieldTo(ownName(table.names)) }),
          fields: one.fields.map((field) => ({ ...field, ...renaming(field.key) })),
        };
      }),
    [tables, scope, given, actions, reference],
  );

  const rename = useSchemaChange(({ one, name }: { one: Given; name: string }) =>
    one.save({ ...one.labels, [reference]: name }, name),
  );

  /** Those that can be translated. The others are typed by hand. */
  async function translated(name: string): Promise<Labels> {
    const wanted = [...new Set<Language>(["en", ...others])].filter((one) => one !== reference);
    const found = await Promise.all(
      wanted.map(async (to) => {
        const body: NameToTranslate = { name, from: reference, to };
        const answer = await api<ProposedName>("POST", "/schemas/translation", body).catch(() => null);
        return answer?.name ? [[to, answer.name] as const] : [];
      }),
    );
    return { [reference]: name, ...Object.fromEntries(found.flat()) };
  }

  const add = useSchemaChange(async ({ table: key, name }: { table: string; name: string }) => {
    const table = tableOf(scope, key)!;
    const labels = await translated(name);
    // The key comes from it: whoever adds the field gives it, in the grid.
    if (!labels.en) return { table: key, labels, field: null };
    const adding = possible(actions?.tables[key], "add_field")!;
    const schema = schemaOf(scope, table);
    const input: FieldInput = {
      key: keyFor(labels.en, schema?.fields.map((field) => field.key) ?? []),
      labels: namesToSend(tenant, labels, "labels."),
      type: "text",
      multiple: false,
      required: false,
      nested_schema_id: null,
      position: null,
    };
    const id = schema?.id ?? (await perform<Schema>(adding, "PUT", `/schemas/tables/${table.target}`)).id;
    const field = await perform<Field>(adding, "POST", `/schemas/${id}/fields`, input);
    return { table: key, labels, field };
  });

  const menu = useDiagramMenu();
  const { object } = scope.main;
  const { mutateAsync: renameIt, reset: forgetRename } = rename;
  const { mutateAsync: addIt, reset: forgetAdd } = add;
  const onRename = useCallback(
    async (selection: Selection, name: string) => {
      forgetAdd();
      if (selection.kind === "link") return true;
      const field = selection.kind === "field" ? selection.field : undefined;
      const one = given.get(lineOf(selection.table, field));
      if (!one) return true;
      return renameIt({ one, name }).then(
        () => true,
        () => false,
      );
    },
    [given, renameIt, forgetAdd],
  );
  const onAdd = async (table: string, name: string) => {
    forgetRename();
    const made = await addIt({ table, name }).catch(() => null);
    if (!made) return false;
    const { field, labels } = made;
    const place: Place = field
      ? { kind: "field", table, field: field.id }
      : { kind: "newField", table, group: null };
    const state: Arrival = field
      ? { notice: t.objects.fieldCreated(named(field.labels)) }
      : {
          notice: t.objects.englishMissing,
          typing: { object, place, draft: newDraft(scope, tableOf(scope, table)!, labels), changed: true },
        };
    void navigate(path(pathTo(object, place)), { state });
    return true;
  };
  return (
    <>
      <ErrorNote error={rename.error ?? add.error ?? menu.error} />
      <Diagram {...props} tables={shown} menuOf={menu.menuOf} onAdd={onAdd} onRename={onRename} />
    </>
  );
}
