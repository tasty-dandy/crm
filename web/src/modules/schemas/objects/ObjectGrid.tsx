import { useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { OwnObject } from "../../../api/types/OwnObject.ts";
import type { OwnObjectInput } from "../../../api/types/OwnObjectInput.ts";
import type { OwnObjectUpdate } from "../../../api/types/OwnObjectUpdate.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { Button, SaveButton, useUnsavedChanges } from "../../../ui/controls.tsx";
import { useTyped } from "../../../ui/typing.ts";
import { useRefusalsGroup } from "../../refusals/useRefusalsGroup.ts";
import { useFillGroup } from "../../services/FillGroup.tsx";
import { objectKeyFor, ownObjectName } from "../keys.ts";
import { useDuplicateRules, useSchemaChange } from "../queries.ts";
import { Asked } from "./Asked.tsx";
import { useArrivals } from "./FieldGrid.tsx";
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
import { addedFields, nativeFields } from "./model.ts";
import { useForeseen } from "./foreseen.tsx";
import { useModuleLock } from "./ModuleGrid.tsx";
import { keyOf, namesToSend } from "./naming.ts";
import { groupsIn, isAsked, propertyOf } from "./parameters.ts";
import { pathTo, pathToModule } from "./place.ts";
import { followed } from "./plurals.ts";
import { AskedRemoval } from "./Removal.tsx";
import { useTableDeletion } from "./queries.ts";
import { SeeArchived } from "./SeeArchived.tsx";
import { changedRetention, retentionOf, retentionValues } from "./retention.ts";
import { type Arrival, useObject } from "./scope.ts";
import { TableActions } from "./TableActions.tsx";
import { archivedGroup, linksGroup, rulesGroup, shortKey } from "./TableGrid.tsx";

/** What can be typed for an object. */
type Draft = OwnObjectUpdate;

const PLURALS = "plurals.";

const valuesOf = ({ labels, plurals, ...rest }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  ...nameValues(plurals, PLURALS),
  ...retentionValues(rest),
});

function changed(draft: Draft, property: string, value: Value): Draft {
  const labels = renamed(draft.labels, property, value);
  if (labels) {
    return { ...draft, labels, plurals: followed(draft.plurals, draft.labels, labels) };
  }
  const plurals = renamed(draft.plurals, property, value, PLURALS);
  return plurals ? { ...draft, plurals } : changedRetention(draft, property, value);
}

interface ObjectProps {
  table: StructureTable;
  object: OwnObject;
  module: OwnModule;
}

/** An object that the tenant made: its key never changes. */
export const ObjectGrid = (props: ObjectProps) => (
  <Asked path={`modules/${props.module.key}/objects/${props.object.key}`}>
    {(form) => <Known {...props} form={form} />}
  </Asked>
);

function Known({ table, object, module, form }: ObjectProps & { form: ActionForm }) {
  const { path, perform } = useTenant();
  const { scope, open } = useObject();
  const deletion = useTableDeletion(scope.main.block, table.key);
  const navigate = useNavigate();
  const { state } = useLocation();
  const lock = useModuleLock();
  const locked = lock !== null;
  const { typed, draft, setTyped, sends, keeps } = useTyped<Draft>({
    labels: object.labels,
    plurals: object.plurals,
    ...retentionOf(object),
  });
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  useNamedElsewhere(object.labels, (labels) =>
    setTyped((now) => now && { ...now, labels: labels(now.labels) }),
  );
  useNamedElsewhere(object.plurals, (plurals) =>
    setTyped((now) => now && { ...now, plurals: plurals(now.plurals) }),
  );
  const save = useSchemaChange(
    (input: Draft) => {
      sends(input);
      const url = `/schemas/modules/${module.key}/objects/${object.key}`;
      return perform(form.action, "PUT", url, input);
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  const fill = useFillGroup(table);
  const rules = useDuplicateRules().data;
  const refusals = useRefusalsGroup(table);
  const foreseen = useForeseen(object, draft, form);
  const values = valuesOf(draft);
  const properties: Property[] = [
    ...fill.properties,
    ...form.parameters.filter((one) => isAsked(one, values)).map((one) => propertyOf(one, locked)),
    { ...READ_ONLY, key: "standard", label: t.objects.standard },
    {
      ...READ_ONLY,
      key: "module",
      label: t.objects.module,
      onOpen: () => void navigate(path(pathToModule(module.key))),
    },
    { ...READ_ONLY, key: "native", label: t.objects.native, group: "fields", type: "number" },
    { ...READ_ONLY, key: "added", label: t.objects.added, group: "fields", type: "number" },
  ];
  return (
    <>
      <Grid
        form={toSave}
        subject={locked ? `${table.key} locked` : table.key}
        kind={t.objects.object}
        title={named(object.plurals)}
        lock={lock?.why}
        done={done}
        groups={[
          ...groupsIn(form, "general"),
          { key: "fields", label: t.objects.fields },
          ...linksGroup(scope, table, open),
          ...rulesGroup(rules, table, open),
          ...refusals,
          ...archivedGroup(scope, table, open),
          ...fill.groups,
          ...groupsIn(form, "retention").map((group) => ({ ...group, note: foreseen.note })),
          ...groupsIn(form, "translations"),
        ]}
        properties={properties}
        values={{
          ...values,
          key: shortKey(table.key),
          standard: t.objects.object,
          module: named(module.labels),
          native: nativeFields(scope, table).length,
          added: addedFields(scope, table).length,
        }}
        onChange={(key, value) => {
          setTyped(changed(draft, key, value));
          setDone(null);
        }}
        errors={errorsOf(save.error, properties)}
        {...(!locked && { onSubmit: () => !save.isPending && !foreseen.waits && save.mutate(draft) })}
        actions={<TableActions table={table.key} />}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              <OtherError error={save.error} properties={properties} />
              <SaveButton changed={typed !== null && !foreseen.waits} busy={save.isPending} />
            </>
          )
        }
      />
      {!lock && (
        <AskedRemoval
          action={deletion}
          what={{ kind: "object", module: module.key, object: null, key: object.key }}
          name={named(object.labels)}
          to={pathToModule(module.key)}
        />
      )}
      {leaving.dialog}
    </>
  );
}

/** An object to make in a module, with what the CRM supplies to all of them. */
export const NewObjectGrid = ({ module }: { module: OwnModule }) => (
  <Asked path={`modules/${module.key}/new-object`}>
    {(form) => <New module={module} form={form} />}
  </Asked>
);

function New({ module, form }: { module: OwnModule; form: ActionForm }) {
  const { tenant, path, perform } = useTenant();
  const navigate = useNavigate();
  const origin = useOrigin();
  const lock = useModuleLock();
  const [draft, setDraft] = useState<Draft>({ labels: {} as Labels, plurals: {} as Labels });
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  // One that is taken is refused: the key shown is always the one it gets.
  const key = keyOf(draft.labels, [], objectKeyFor);
  const [asked, setAsked] = useState(key);
  const add = useSchemaChange(
    async ({ labels, plurals }: Draft) => {
      const input: OwnObjectInput = { key, labels: namesToSend(tenant, labels, LABELS), plurals };
      return perform<OwnObject>(form.action, "POST", `/schemas/modules/${module.key}/objects`, input);
    },
    (object) => {
      leaving.release();
      goTo(pathTo(ownObjectName(object)), { notice: t.modules.objectCreated });
    },
  );
  const supplied = { ...READ_ONLY, group: "supplied", multiline: true };
  const properties: Property[] = lock
    ? []
    : [
        ...form.parameters.map((one) => propertyOf(one)),
        { ...supplied, key: "fields", label: t.objects.fields },
        { ...supplied, key: "functions", label: t.modules.functions },
      ];
  const errors = errorsOf(add.error, properties);
  // It was about another key.
  if (asked !== key) delete errors["key"];
  function create() {
    if (add.isPending) return;
    setAsked(key);
    add.mutate(draft);
  }
  return (
    <>
      <Grid
        form={toSave}
        subject={lock ? "new object locked" : "new object"}
        making
        kind={named(module.labels)}
        title={t.modules.newObject}
        lock={lock?.why}
        groups={
          lock
            ? []
            : [
                ...groupsIn(form, "general"),
                { key: "supplied", label: t.modules.supplied },
                ...groupsIn(form, "translations"),
              ]
        }
        properties={properties}
        values={{
          ...valuesOf(draft),
          key,
          fields: t.modules.suppliedFields,
          functions: t.modules.suppliedFunctions,
        }}
        onChange={(property, value) => {
          setDraft(changed(draft, property, value));
          setTouched(true);
        }}
        errors={errors}
        {...(!lock && { onSubmit: create })}
        footer={
          <>
            {lock ? (
              lock.action
            ) : (
              <>
                <OtherError error={add.error} properties={properties} />
                {asked === key && (
                  <SeeArchived
                    error={add.error}
                    what={{ kind: "object", module: module.key, key }}
                  />
                )}
                <Button type="submit" primary busy={add.isPending}>
                  {t.modules.createObject}
                </Button>
              </>
            )}
            <Button onClick={() => void navigate(path(origin ?? pathToModule(module.key)))}>
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
