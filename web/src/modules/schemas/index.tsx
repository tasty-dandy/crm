import { type ComponentType, lazy, Suspense } from "react";
import type { FieldFormat } from "../../api/types/FieldFormat.ts";
import type { FieldType } from "../../api/types/FieldType.ts";
import type { MenuItem, ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName, tableName } from "../../i18n/names.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { isEventTarget, isOwnTarget, ownObjectOf, ownTableName } from "./keys.ts";
import { useApplicationEvents } from "../events/queries.ts";
import { useStructure } from "./objects/queries.ts";
import { ApprovalsPage } from "./ApprovalsPage.tsx";
import { useApprovals, useLinkedTables, useLists, useOwnModules, useOwnObjects, useSchemas } from "./queries.ts";
import { settingAddresses } from "./settingAddresses.ts";
import { isObject, valueText } from "./values.ts";

/** The diagram is heavy: it only comes with the screen that shows it. */
const load = () => import("./objects/ObjectsPage.tsx");
const Objects = lazy(() => load().then((page) => ({ default: page.ObjectsPage }), missingScreen));
const OldProperties = lazy(() => load().then((page) => ({ default: page.OldProperties }), missingScreen));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const looks: Record<string, ObjectLook> = {
  change_request: { icon: "check", color: "orange", path: () => "a-valider" },
  schema: {
    icon: "sliders",
    color: "purple",
    path: () => "objets",
    value: (field, value) =>
      field === "type"
        ? t.schemas.types[value as FieldType]
        : field === "format"
          ? t.schemas.formats[value as FieldFormat]
        : (field === "minimum" || field === "maximum") && value === "today"
          ? t.norms.entryDay
          : undefined,
  },
  list: { icon: "tree", color: "orange", path: () => "objets" },
  layout: {
    icon: "tree",
    color: "orange",
    path: () => "objets",
    value: (field, value) =>
      field === "places" ? t.objects.tables(Object.keys(value as object).length) : undefined,
  },
  module: { icon: "box", color: "orange", path: () => "objets" },
  norm: { icon: "check", color: "orange", path: () => "objets" },
  personal_field: { icon: "sliders", color: "purple", path: () => "objets" },
  searchable_field: { icon: "search", color: "purple", path: () => "objets" },
  duplicate_rule: { icon: "check", color: "orange", path: () => "objets" },
  list_value: { icon: "tree", color: "orange", path: () => "objets" },
  object: { icon: "box", color: "orange", path: () => "objets" },
  reference_record: { icon: "box", color: "orange", path: () => "objets" },
  linked_table: { icon: "tree", color: "orange", path: () => "objets" },
};

/** With the names of the objects that the tenant made. */
function useLooks(): Record<string, ObjectLook> {
  const objects = useOwnObjects().data;
  const linked = useLinkedTables().data;
  const fields = useSchemas().data ?? [];
  const nameOf = (target: string) => {
    const own = objects?.find((one) => target === ownTableName(one));
    return own ? named(own.plurals) : tableName(target);
  };
  return {
    ...looks,
    linked_table: {
      ...looks.linked_table!,
      value: (field, value) => {
        if (field === "kind") {
          return value === "specialization" ? t.linked.specialization : t.objects.part;
        }
        if (field === "host" && typeof value === "string") {
          const host = linked?.find((one) => one.table === value);
          return host ? named(host.labels) : tableName(value);
        }
        return field === "object" && typeof value === "string" ? nameOf(value) : undefined;
      },
    },
    // A field that uses a guard.
    "schema.field": {
      ...looks.schema!,
      path: (id) => {
        const its = fields.find((schema) => schema.fields.some((one) => one.id === id));
        const target = its?.target;
        const own = target && objects?.some((one) => ownTableName(one) === target);
        return own ? `objets/${encodeURIComponent(ownObjectOf(target))}/liaisons/${id}` : "objets";
      },
    },
    schema: {
      ...looks.schema!,
      value: (field, value, whole) =>
        field === "target" && typeof value === "string"
          ? nameOf(value)
          : looks.schema!.value!(field, value, whole),
      owner: (owner) => {
        const { target, name } = owner as { target: string | null; name: string };
        const own = objects?.find((one) => target === ownTableName(one));
        if (own) return named(own.plurals);
        const table = linked?.find((one) => one.table === target);
        if (table) return named(table.labels);
        return target && !isEventTarget(target) ? tableName(target) : name;
      },
    },
  };
}

const menu = (): MenuItem[] => [
  { path: "objets", label: t.objects.title, icon: "tree", color: "orange" },
];

const toApprove = (count: number): MenuItem => ({
  path: "a-valider",
  label: t.schemas.approvals.title,
  icon: "check",
  color: "teal",
  count,
});

/** The objects, and their custom properties: the other blocks show theirs with these components. */
export const schemas: ScreenModule = {
  useTenantPart: () => {
    const { data } = useApprovals();
    const count = data?.changes.length ?? 0;
    return {
      objects: useLooks(),
      // Only for who can accept some.
      menu: () => [...(data?.approver || count > 0 ? [toApprove(count)] : []), ...menu()],
    };
  },
  menu,
  objects: looks,
  useObjects: () => {
    const schemas = useSchemas().data ?? [];
    const tables = useLinkedTables().data ?? [];
    const known = {
      structure: useStructure().data,
      schemas,
      tables,
      lists: useLists().data ?? [],
      modules: useOwnModules().data ?? [],
      objects: useOwnObjects().data ?? [],
      events: useApplicationEvents().data?.own ?? [],
    };
    const looks = Object.fromEntries(
      Object.entries(useLooks()).map(([object, look]) => {
        const at = settingAddresses(known)[object];
        return [object, at ? { ...look, at } : look];
      }),
    );
    // Of a field that the CRM supplies: its name, and that of its table.
    const supplied = known.structure?.tables.filter(({ kind }) => kind !== "list") ?? [];
    const fieldName = (key: string) => {
      const fields = supplied.flatMap(({ fields }) => fields).filter((one) => one.key === key);
      const names = new Set(fields.map((one) => ownName(one.names)));
      // Two tables can have different ones with the same key.
      return names.size === 1 ? [...names][0] : undefined;
    };
    const ofField: Partial<ObjectLook> = {
      title: fieldName,
      value: (field, value) => {
        if (field === "key") return fieldName(String(value));
        const table = supplied.find(({ key }) => key === value);
        return table && ownName(table.names);
      },
    };
    return {
      ...looks,
      personal_field: { ...looks.personal_field!, ...ofField },
      searchable_field: { ...looks.searchable_field!, ...ofField },
      reference_record: {
        ...looks.reference_record!,
        value: (field, value) => {
          if (field === "linked" && isObject(value)) {
            const counts = Object.entries(value).map(([key, rows]) => {
              const table = tables.find((one) => one.key === key);
              const name = table ? named(table.labels) : key;
              return name + t.common.colon + t.linked.rows(Array.isArray(rows) ? rows.length : 0);
            });
            return counts.join(", ");
          }
          if (field !== "extended" || !isObject(value)) return undefined;
          // Nothing tells which object it is for: one that has all of these.
          const keys = Object.keys(value);
          const schema = schemas.find(
            ({ target, fields }) =>
              // Not the lines of one, that have a target as well.
              target && isOwnTarget(target) && !isEventTarget(target) &&
              !target.includes("__") && keys.every((key) => fields.some((one) => one.key === key)),
          );
          return schema?.fields
            .flatMap((one) => {
              const its = value[one.key];
              if (its === undefined) return [];
              return [named(one.labels) + t.common.colon + valueText(one, its, schemas)];
            })
            .join(", ");
        },
      },
    };
  },
  routes: [
    { path: "a-valider", element: <ApprovalsPage /> },
    { path: "objets", element: shown(Objects) },
    { path: "objets/:object/*", element: shown(Objects) },
    { path: "proprietes", element: shown(OldProperties) },
    { path: "proprietes/groupes/:id", element: shown(OldProperties) },
  ],
};
