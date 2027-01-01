import { useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { Labels } from "../../../api/types/Labels.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { OwnObject } from "../../../api/types/OwnObject.ts";
import type { OwnObjectInput } from "../../../api/types/OwnObjectInput.ts";
import type { OwnObjectUpdate } from "../../../api/types/OwnObjectUpdate.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { capital, languageName } from "../../../i18n/words.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, LinkButton, useUnsavedChanges } from "../../../ui/controls.tsx";
import { useFillGroup } from "../../services/FillGroup.tsx";
import { objectKeyFor, ownObjectName } from "../keys.ts";
import { useSchemaChange } from "../queries.ts";
import { useArrivals } from "./FieldGrid.tsx";
import {
  errorsOf,
  Grid,
  LABELS,
  nameProperties,
  nameValues,
  newNameProperties,
  OtherError,
  renamed,
  translations,
  useNamedElsewhere,
} from "./Grid.tsx";
import { AddTableButton } from "./LinkedGrid.tsx";
import { READ_ONLY } from "./ListGrid.tsx";
import { addedFields, nativeFields } from "./model.ts";
import { useModuleLock } from "./ModuleGrid.tsx";
import { keyOf, namesToSend } from "./naming.ts";
import { pathTo, pathToModule } from "./place.ts";
import { followed } from "./plurals.ts";
import { RemoveButton } from "./Removal.tsx";
import { SeeArchived } from "./SeeArchived.tsx";
import { type Arrival, useObject } from "./scope.ts";
import { AddFieldButton, archivedGroup, linksGroup, shortKey } from "./TableGrid.tsx";

/** What can be typed for an object. */
type Draft = OwnObjectUpdate;

const PLURALS = "plurals.";

/** Its names, each with the one of several of them. */
function withPlurals(names: Property[], tenant: TenantAccess, readOnly: boolean): Property[] {
  const [own, ...others] = languagesOf(tenant);
  const plural = (language: string, label: string, group: string): Property => ({
    key: PLURALS + language,
    label,
    group,
    type: "text",
    required: language === own,
    readOnly,
  });
  const [name, ...rest] = names;
  return [
    name!,
    plural(own, t.modules.plural, "general"),
    ...rest,
    ...others.map((language) =>
      plural(language, t.modules.pluralIn(capital(languageName(language))), "translations"),
    ),
  ];
}

const valuesOf = ({ labels, plurals }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  ...nameValues(plurals, PLURALS),
});

function changed(draft: Draft, property: string, value: Value): Draft {
  const labels = renamed(draft.labels, property, value);
  if (labels) {
    return { ...draft, labels, plurals: followed(draft.plurals, draft.labels, labels) };
  }
  const plurals = renamed(draft.plurals, property, value, PLURALS);
  return plurals ? { ...draft, plurals } : draft;
}

const GENERAL = (): Group => ({ key: "general", label: t.objects.general });

/** An object that the tenant made: its key never changes. */
export function ObjectGrid({
  table,
  object,
  module,
}: {
  table: StructureTable;
  object: OwnObject;
  module: OwnModule;
}) {
  const { tenant, path, api, can } = useTenant();
  const { scope, open } = useObject();
  const navigate = useNavigate();
  const { state } = useLocation();
  const lock = useModuleLock();
  const locked = lock !== null;
  const [typed, setTyped] = useState<Draft | null>(null);
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const draft = typed ?? { labels: object.labels, plurals: object.plurals };
  useNamedElsewhere(object.labels, (labels) =>
    setTyped((now) => now && { ...now, labels: { ...now.labels, ...labels } }),
  );
  useNamedElsewhere(object.plurals, (plurals) =>
    setTyped((now) => now && { ...now, plurals: { ...now.plurals, ...plurals } }),
  );
  const save = useSchemaChange(
    (input: Draft) => api("PUT", `/schemas/modules/${module.key}/objects/${object.key}`, input),
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const fill = useFillGroup(table);
  const properties: Property[] = [
    ...fill.properties,
    ...withPlurals(nameProperties(tenant, locked), tenant, locked),
    { ...READ_ONLY, key: "key", label: t.objects.key },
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
          GENERAL(),
          { key: "fields", label: t.objects.fields },
          ...linksGroup(scope, table, open),
          ...archivedGroup(scope, table, open),
          ...fill.groups,
          ...translations(tenant),
        ]}
        properties={properties}
        values={{
          ...valuesOf(draft),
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
        {...(!locked && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          <>
            {lock ? (
              lock.action
            ) : (
              <>
                <OtherError error={save.error} properties={properties} />
                {/* Only once there is something to save: the fields come first. */}
                {typed && (
                  <Button type="submit" primary busy={save.isPending}>
                    {t.common.save}
                  </Button>
                )}
              </>
            )}
            {can(`${ownObjectName(object)}.read`) && (
              <LinkButton to={path(`fiches/${object.module}/${object.key}`)}>{t.modules.seeRecords}</LinkButton>
            )}
            <AddFieldButton table={table} />
            <AddTableButton table={table} />
            {!lock && (
              <RemoveButton
                what={{ kind: "object", module: module.key, object: null, key: object.key }}
                name={named(object.labels)}
                to={pathToModule(module.key)}
              />
            )}
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}

/** An object to make in a module, with what the CRM supplies to all of them. */
export function NewObjectGrid({ module }: { module: OwnModule }) {
  const { tenant, path, api } = useTenant();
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
      return api<OwnObject>("POST", `/schemas/modules/${module.key}/objects`, input);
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
        ...withPlurals(newNameProperties(tenant, false), tenant, false),
        { ...READ_ONLY, key: "key", label: t.objects.key, help: t.objects.keyHelp },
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
                GENERAL(),
                { key: "supplied", label: t.modules.supplied },
                ...translations(tenant),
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
