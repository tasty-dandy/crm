import { type ReactNode, useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ModuleForm } from "../../../api/types/ModuleForm.ts";
import type { ModuleInput } from "../../../api/types/ModuleInput.ts";
import type { ModuleUpdate } from "../../../api/types/ModuleUpdate.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import type { ExtendedSchema } from "../schema.ts";
import { useOpenBatch } from "../../../core/Batch.tsx";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Group, Value } from "../../../property-grid/index.ts";
import { Button, ErrorNote, SaveButton, useUnsavedChanges, SavingButton } from "../../../ui/controls.tsx";
import { moduleKeyFor } from "../keys.ts";
import { useSchemaChange } from "../queries.ts";
import { useArrivals } from "./FieldGrid.tsx";
import {
  errorsOf,
  Grid,
  LABELS,
  nameValues,
  OtherError,
  renamed,
} from "./Grid.tsx";
import { EnvironmentsButton } from "./ListGrid.tsx";
import { objectsOf } from "./model.ts";
import { keyOf, namesToSend } from "./naming.ts";
import { neededBy } from "./needs.ts";
import { groupOf, propertyOf } from "./parameters.ts";
import { pathTo, pathToModule } from "./place.ts";
import { useModuleForm } from "./queries.ts";
import { RemoveButton } from "./Removal.tsx";
import { SeeArchived } from "./SeeArchived.tsx";
import type { Arrival } from "./scope.ts";
import { type Use, usesOf } from "./uses.ts";

/** What can be typed for a module. */
type Draft = ModuleUpdate;

const DESCRIPTIONS = "descriptions.";
const NEEDS = "needs.";

interface Props {
  structure: Structure;
  /** Those that the tenant made. */
  modules: OwnModule[];
}

/** Why something cannot be changed, and what to do about it. */
export interface Lock {
  why: ReactNode;
  action: ReactNode;
}

/** Why modules cannot be changed here, if they cannot, and what to do about it. */
export function useModuleLock(
  elsewhere = t.modules.elsewhere,
  notOpen = t.modules.notOpen,
): Lock | null {
  const { tenant, production, can } = useTenant();
  if (!can("schemas.create_modules")) {
    return {
      why: (
        <>
          <strong>{t.common.readOnly}</strong> {t.common.askAccess(t.modules.toEdit, tenant.name)}
        </>
      ),
      action: null,
    };
  }
  return !production || tenant.settings_locked
    ? whereToChange(Boolean(production), tenant, elsewhere, notOpen)
    : null;
}

/** The same for the page of a record: a production that keeps no version changes its own. */
export function useScreenLock(): Lock | null {
  const { tenant, production } = useTenant();
  const { elsewhere, notOpen } = t.arrange;
  return tenant.settings_locked
    ? whereToChange(Boolean(production), tenant, elsewhere, notOpen)
    : null;
}

const whereToChange = (
  copy: boolean,
  { is_admin, changes_settings }: TenantAccess,
  elsewhere: string,
  notOpen: string,
): Lock =>
  copy
    ? { why: notOpen, action: changes_settings && <OpenBatch /> }
    : // Only administrators have this page.
      { why: elsewhere, action: is_admin && <EnvironmentsButton /> };

function OpenBatch() {
  const open = useOpenBatch();
  return (
    <>
      <ErrorNote error={open.error} />
      <Button primary busy={open.isPending} onClick={() => open.mutate()}>
        {t.environments.changeSettings}
      </Button>
    </>
  );
}

/** A module to open. */
interface Opened {
  key: string;
  name: string;
  to: string;
}

/** Those that can be needed: the blocks of the CRM, then the modules of the tenant. */
function openable({ structure, modules }: Props): Opened[] {
  const blocks = structure.blocks.flatMap(({ key, names }): Opened[] => {
    const first = objectsOf(structure).find(({ block }) => block === key);
    return first ? [{ key, name: ownName(names), to: pathTo(first.object) }] : [];
  });
  const own = modules.map(({ key, labels }) => ({ key, name: named(labels), to: pathToModule(key) }));
  return [...blocks, ...own.toSorted((a, b) => a.name.localeCompare(b.name, culture))];
}

const valuesOf = ({ labels, descriptions, needs }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  ...nameValues(descriptions, DESCRIPTIONS),
  ...Object.fromEntries(needs.map((key) => [NEEDS + key, true])),
});

function changed(draft: Draft, property: string, value: Value): Draft {
  const labels = renamed(draft.labels, property, value);
  if (labels) return { ...draft, labels };
  const descriptions = renamed(draft.descriptions, property, value, DESCRIPTIONS);
  if (descriptions) return { ...draft, descriptions };
  const needed = property.slice(NEEDS.length);
  const others = draft.needs.filter((key) => key !== needed);
  return { ...draft, needs: value ? [...others, needed] : others };
}

/** Shows a grid once the server told what it asks. */
function Asked({
  module,
  children,
}: {
  /** `null` for a new one. */
  module: string | null;
  children: (form: ModuleForm) => ReactNode;
}) {
  const { data, error } = useModuleForm(module);
  return data ? children(data) : <ErrorNote error={error} />;
}

/** Modules to open. */
function useRows(): (key: string, label: string, items: Opened[]) => Group {
  const { path } = useTenant();
  const navigate = useNavigate();
  return (key, label, items) => ({
    key,
    label,
    rows: {
      items: items.map((one) => ({ key: one.key, label: one.name })),
      empty: t.modules.none,
      onOpen: (opened) => {
        const to = items.find((one) => one.key === opened)?.to;
        if (to) void navigate(path(to));
      },
    },
  });
}

/** What it has that leads to the modules that it needs. */
const itsUses = (uses: Use[], open: (to: string) => void): Group => ({
  key: "uses",
  label: t.linked.uses,
  rows: {
    items: uses.map(({ key, label, detail }) => ({ key, label, detail })),
    empty: t.linked.nothing,
    onOpen: (opened) => {
      const to = uses.find(({ key }) => key === opened)?.to;
      if (to) open(to);
    },
  },
});

interface NeedsProps {
  module: OwnModule;
  typing: NonNullable<Arrival["typing"]>;
}

/**
 * What a module needs, and nothing else, for a field that misses an object: goes back to it,
 * with what was typed there.
 */
export const NeedsGrid = (props: NeedsProps) => (
  <Asked module={props.module.key}>{(form) => <Needs {...props} form={form} />}</Asked>
);

function Needs({ module, typing, form }: NeedsProps & { form: ModuleForm }) {
  const { perform } = useTenant();
  const lock = useModuleLock();
  const { labels, descriptions } = module;
  const [needs, setNeeds] = useState<string[] | null>(null);
  const draft = { labels, descriptions, needs: needs ?? module.needs };
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(needs !== null || typing.changed, toSave);
  const goTo = useArrivals(leaving.leave);
  const back = (arrival: Arrival) => {
    leaving.release();
    goTo(pathTo(typing.object, typing.place), arrival);
  };
  const save = useSchemaChange(
    (input: ModuleUpdate) => perform(form.action, "PUT", `/schemas/modules/${module.key}`, input),
    () => back({ notice: t.links.modulesSaved, typing: { ...typing, changed: true } }),
  );
  const ofNeeds = ({ group }: { group: string }) => group === "needs";
  const properties = lock ? [] : form.parameters.filter(ofNeeds).map((one) => propertyOf(one));
  return (
    <>
      <Grid
        form={toSave}
        subject={`${module.key} needs${lock ? " locked" : ""}`}
        kind={named(labels)}
        title={t.links.chooseModules}
        lock={lock?.why}
        groups={lock ? [] : form.groups.filter(({ key }) => key === "needs").map(groupOf)}
        properties={properties}
        values={valuesOf(draft)}
        onChange={(key, value) => setNeeds(changed(draft, key, value).needs)}
        errors={errorsOf(save.error, properties)}
        {...(!lock && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          <>
            {lock ? (
              lock.action
            ) : (
              <>
                <OtherError error={save.error} properties={properties} />
                <SavingButton busy={save.isPending}>{t.links.saveAndReturn}</SavingButton>
              </>
            )}
            <Button onClick={() => back(typing.changed ? { typing } : {})}>
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}

interface ModuleProps extends Props {
  module: OwnModule;
  schemas: ExtendedSchema[];
  lists: ValueList[];
}

/** A module that the tenant made: its key never changes. */
export const ModuleGrid = (props: ModuleProps) => (
  <Asked module={props.module.key}>{(form) => <Known {...props} form={form} />}</Asked>
);

function Known({
  structure,
  modules,
  module,
  schemas,
  lists,
  form,
}: ModuleProps & { form: ModuleForm }) {
  const { tenant, production, path, perform } = useTenant();
  const navigate = useNavigate();
  const { state } = useLocation();
  const lock = useModuleLock();
  const locked = lock !== null;
  const rows = useRows();
  const [typed, setTyped] = useState<Draft | null>(null);
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const { labels, descriptions, needs } = module;
  const draft = typed ?? { labels, descriptions, needs };
  const save = useSchemaChange(
    (input: ModuleUpdate) => perform(form.action, "PUT", `/schemas/modules/${module.key}`, input),
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const all = openable({ structure, modules });
  // What it needs is then a list of modules to open.
  const properties = form.parameters
    .filter(({ group }) => !(locked && group === "needs"))
    .map((one) => propertyOf(one, locked));
  const group = (key: string) => form.groups.filter((one) => one.key === key).map(groupOf);
  const usedBy = neededBy(modules, module.key).map((one) => one.key);
  return (
    <>
      <Grid
        form={toSave}
        // The button that starts the changes goes with the lock.
        subject={locked ? `${module.key} locked` : module.key}
        // A copy is one of the same company.
        kind={t.modules.oneOf((production ?? tenant).name)}
        title={named(module.labels)}
        lock={lock?.why}
        done={done}
        groups={[
          ...group("general"),
          ...(locked
            ? [rows("needs", t.modules.needs, all.filter(({ key }) => needs.includes(key)))]
            : group("needs")),
          ...(needs.length > 0
            ? [itsUses(usesOf(structure, schemas, lists, module), (to) => void navigate(path(to)))]
            : []),
          rows("neededBy", t.modules.neededBy, all.filter(({ key }) => usedBy.includes(key))),
          ...group("translations"),
        ]}
        properties={properties}
        values={{ ...valuesOf(draft), key: module.key }}
        onChange={(key, value) => {
          setTyped(changed(draft, key, value));
          setDone(null);
        }}
        errors={errorsOf(save.error, properties)}
        {...(!locked && { onSubmit: () => !save.isPending && save.mutate(draft) })}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              <OtherError error={save.error} properties={properties} />
              <SaveButton changed={typed !== null} busy={save.isPending} />
              <RemoveButton
                what={{ kind: "module", module: module.key, object: null, key: module.key }}
                name={named(module.labels)}
                to="objets"
              />
            </>
          )
        }
      />
      {leaving.dialog}
    </>
  );
}

export const NewModuleGrid = () => (
  <Asked module={null}>{(form) => <New form={form} />}</Asked>
);

function New({ form }: { form: ModuleForm }) {
  const { tenant, production, path, perform } = useTenant();
  const navigate = useNavigate();
  const lock = useModuleLock();
  const [draft, setDraft] = useState<Draft>({
    labels: {} as Labels,
    descriptions: {} as Labels,
    needs: [],
  });
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  // One that is taken is refused: the key shown is always the one it gets.
  const key = keyOf(draft.labels, [], moduleKeyFor);
  const [asked, setAsked] = useState(key);
  const add = useSchemaChange(
    async ({ labels, ...rest }: Draft) => {
      const input: ModuleInput = { key, labels: namesToSend(tenant, labels, LABELS), ...rest };
      return perform<OwnModule>(form.action, "POST", "/schemas/modules", input);
    },
    (module) => {
      leaving.release();
      goTo(pathToModule(module.key), { notice: t.modules.created });
    },
  );
  const properties = lock ? [] : form.parameters.map((one) => propertyOf(one));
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
        subject={lock ? "new locked" : "new"}
        making
        kind={
          production ? t.modules.testEnvironment(tenant.name) : t.modules.oneOf(tenant.name)
        }
        title={t.modules.add}
        lock={lock?.why}
        groups={lock ? [] : form.groups.map(groupOf)}
        properties={properties}
        values={{ ...valuesOf(draft), key }}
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
                  <SeeArchived error={add.error} what={{ kind: "module", module: key, key }} />
                )}
                <Button type="submit" primary busy={add.isPending}>
                  {t.modules.create}
                </Button>
              </>
            )}
            <Button onClick={() => void navigate(path("objets"))}>{t.common.cancel}</Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
