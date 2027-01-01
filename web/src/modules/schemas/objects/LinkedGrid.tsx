/** The tables that the modules of the tenant link to an object, its own or one of the CRM. */
import { useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { LinkedTable } from "../../../api/types/LinkedTable.ts";
import type { LinkedTableInput } from "../../../api/types/LinkedTableInput.ts";
import type { LinkedTableUpdate } from "../../../api/types/LinkedTableUpdate.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, LinkButton, useUnsavedChanges, SaveButton } from "../../../ui/controls.tsx";
import { useFillGroup } from "../../services/FillGroup.tsx";
import { objectKeyFor } from "../keys.ts";
import { useDuplicateRules, useSchemaChange } from "../queries.ts";
import { Asked } from "./Asked.tsx";
import { CancelButton, useArrivals } from "./FieldGrid.tsx";
import {
  errorsOf,
  Grid,
  LABELS,
  nameValues,
  OtherError,
  renamed,
  useNamedElsewhere,
} from "./Grid.tsx";
import { READ_ONLY } from "./ListGrid.tsx";
import { addedFields, inText, nativeFields, ownerOf } from "./model.ts";
import { useModuleLock } from "./ModuleGrid.tsx";
import { keyOf, namesToSend } from "./naming.ts";
import { neededBy } from "./needs.ts";
import { groupsIn, propertyOf } from "./parameters.ts";
import { newModulePath, pathTo, pathToModule } from "./place.ts";
import { AskedRemoval } from "./Removal.tsx";
import { type Arrival, useObject } from "./scope.ts";
import { TableActions } from "./TableActions.tsx";
import { archivedGroup, linksGroup, rulesGroup } from "./TableGrid.tsx";

interface LinkedProps {
  table: StructureTable;
  linked: LinkedTable;
  module: OwnModule;
}

/** One of them: neither its object nor its key ever changes. */
export const LinkedGrid = (props: LinkedProps) => (
  <Asked
    path={`modules/${props.module.key}/linked_tables/${props.linked.object}/${props.linked.key}`}
  >
    {(form) => <Known {...props} form={form} />}
  </Asked>
);

function Known({ table, linked, module, form }: LinkedProps & { form: ActionForm }) {
  const { path, perform } = useTenant();
  const { scope, open } = useObject();
  const navigate = useNavigate();
  const { state } = useLocation();
  const lock = useModuleLock();
  const locked = lock !== null;
  const [typed, setTyped] = useState<Labels | null>(null);
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const labels = typed ?? linked.labels;
  useNamedElsewhere(linked.labels, (labels) => setTyped((now) => now && { ...now, ...labels }));
  const owner = ownerOf(scope, table) ?? scope.main;
  const save = useSchemaChange(
    (input: LinkedTableUpdate) =>
      perform(
        form.action,
        "PUT",
        `/schemas/modules/${module.key}/linked_tables/${linked.object}/${linked.key}`,
        input,
      ),
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const fill = useFillGroup(table);
  const rules = useDuplicateRules().data;
  const properties: Property[] = [
    ...fill.properties,
    ...form.parameters.map((one) => propertyOf(one, locked)),
    { ...READ_ONLY, key: "standard", label: t.objects.standard },
    {
      ...READ_ONLY,
      key: "object",
      label: t.objects.object,
      onOpen: () => open({ kind: "table", table: owner.key }),
    },
    {
      ...READ_ONLY,
      key: "module",
      label: t.objects.module,
      onOpen: () => void navigate(path(pathToModule(module.key))),
    },
    { ...READ_ONLY, key: "history", label: t.objects.history, type: "boolean" },
    { ...READ_ONLY, key: "native", label: t.objects.native, group: "fields", type: "number" },
    { ...READ_ONLY, key: "added", label: t.objects.added, group: "fields", type: "number" },
  ];
  return (
    <>
      <Grid
        form={toSave}
        subject={locked ? `${table.key} locked` : table.key}
        kind={t.objects.part}
        title={named(linked.labels)}
        lock={lock?.why}
        done={done}
        groups={[
          ...groupsIn(form, "general"),
          { key: "fields", label: t.objects.fields },
          ...linksGroup(scope, table, open),
          ...rulesGroup(rules, table, open),
          ...archivedGroup(scope, table, open),
          ...fill.groups,
          ...groupsIn(form, "translations"),
        ]}
        properties={properties}
        values={{
          ...nameValues(labels),
          key: linked.key,
          standard: t.objects.part,
          object: ownName(owner.one),
          module: named(module.labels),
          // The server refuses a table whose changes are not kept.
          history: true,
          native: nativeFields(scope, table).length,
          added: addedFields(scope, table).length,
        }}
        onChange={(key, value) => {
          setTyped(renamed(labels, key, value) ?? labels);
          setDone(null);
        }}
        errors={errorsOf(save.error, properties)}
        {...(!locked && { onSubmit: () => !save.isPending && save.mutate({ labels }) })}
        actions={<TableActions table={table.key} />}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              <OtherError error={save.error} properties={properties} />
              <SaveButton changed={typed !== null} busy={save.isPending} />
            </>
          )
        }
      />
      {!lock && (
        <AskedRemoval
          what={{
            kind: "table",
            module: module.key,
            object: linked.object,
            key: linked.key,
          }}
          name={named(linked.labels)}
          to={pathTo(scope.main.object)}
        />
      )}
      {leaving.dialog}
    </>
  );
}

/** Another one, for the object on the screen. */
export function NewLinkedGrid({ modules }: { modules: OwnModule[] }) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const { scope } = useObject();
  const { main, structure } = scope;
  const lock = useModuleLock();
  const own = modules.find(({ key }) => key === main.block);
  // Never in another module of the tenant than that of the object.
  const homes = own
    ? [own]
    : neededBy(modules, main.block).toSorted((a, b) =>
        named(a.labels).localeCompare(named(b.labels), culture),
      );
  if (!lock && homes.length > 0) {
    return (
      <Asked path={`tables/${main.target}/new-linked-table`}>
        {(form) => <New only={homes.length === 1 ? homes[0]!.key : null} form={form} />}
      </Asked>
    );
  }
  const block = structure.blocks.find(({ key }) => key === main.block);
  return (
    <Grid
      subject="new table locked"
      kind={ownName(main.one)}
      title={t.linked.newTable}
      lock={lock?.why ?? t.linked.noModule(block ? ownName(block.names) : main.block)}
      groups={
        !lock && modules.length > 0
          ? [
              {
                key: "modules",
                label: t.linked.yourModules,
                rows: {
                  items: modules.map(({ key, labels }) => ({ key, label: named(labels) })),
                  empty: "",
                  onOpen: (module) => void navigate(path(pathToModule(module))),
                },
              },
            ]
          : []
      }
      properties={[]}
      values={{}}
      footer={
        <>
          {lock ? (
            lock.action
          ) : (
            modules.length === 0 && (
              <LinkButton to={path(newModulePath)}>{t.modules.add}</LinkButton>
            )
          )}
          <CancelButton to={{ kind: "table", table: main.key }} />
        </>
      }
    />
  );
}

/** `only`: the module where it will be, when there is no other. */
function New({ only, form }: { only: string | null; form: ActionForm }) {
  const { tenant, perform } = useTenant();
  const { main } = useObject().scope;
  const [labels, setLabels] = useState<Labels>({});
  const [module, setModule] = useState(only);
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  // One that is taken is refused: the key shown is always the one it gets.
  const key = keyOf(labels, [], objectKeyFor);
  const [asked, setAsked] = useState(key);
  const add = useSchemaChange(
    async () => {
      const input: LinkedTableInput = {
        object: main.target!,
        key,
        labels: namesToSend(tenant, labels, LABELS),
      };
      if (!module) throw new ApiError(422, "invalid", "module", { reason: "required" });
      return perform<LinkedTable>(form.action, "POST", `/schemas/modules/${module}/linked_tables`, input);
    },
    ({ table }) => {
      leaving.release();
      goTo(pathTo(main.object, { kind: "table", table }), { notice: t.linked.created });
    },
  );
  const supplied = { ...READ_ONLY, group: "supplied", multiline: true };
  const properties: Property[] = [
    ...form.parameters.map((one) => propertyOf(one)),
    { ...supplied, key: "fields", label: t.objects.fields },
    { ...supplied, key: "history", label: t.objects.history },
  ];
  const errors = errorsOf(add.error, properties);
  // It was about another key.
  if (asked !== key) delete errors["key"];
  const one = inText(main.one);
  return (
    <>
      <Grid
        form={toSave}
        subject="new table"
        making
        kind={ownName(main.one)}
        title={t.linked.newTable}
        groups={[
          ...groupsIn(form, "general"),
          { key: "supplied", label: t.modules.supplied },
          ...groupsIn(form, "translations"),
        ]}
        properties={properties}
        values={{
          ...nameValues(labels),
          key,
          module,
          fields: t.linked.suppliedFields(one),
          history: t.linked.suppliedHistory(one),
        }}
        onChange={(property, value) => {
          if (property === "module") setModule(value === null ? null : String(value));
          else setLabels(renamed(labels, property, value) ?? labels);
          setTouched(true);
        }}
        errors={errors}
        onSubmit={() => {
          if (add.isPending) return;
          setAsked(key);
          add.mutate(undefined);
        }}
        footer={
          <>
            <OtherError error={add.error} properties={properties} />
            <Button type="submit" primary busy={add.isPending}>
              {t.linked.createTable}
            </Button>
            <CancelButton to={{ kind: "table", table: main.key }} />
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
