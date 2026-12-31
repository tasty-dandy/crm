import { type ReactNode, useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ModuleInput } from "../../../api/types/ModuleInput.ts";
import type { ModuleUpdate } from "../../../api/types/ModuleUpdate.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import type { ExtendedSchema } from "../schema.ts";
import { useOpenBatch } from "../../../core/Batch.tsx";
import { languagesOf } from "../../../core/languages.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { languageName } from "../../../i18n/words.ts";
import type { Group, Property, Value } from "../../../property-grid/index.ts";
import { Button, ErrorNote, useUnsavedChanges } from "../../../ui/controls.tsx";
import { moduleKeyFor } from "../keys.ts";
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
} from "./Grid.tsx";
import { EnvironmentsButton, READ_ONLY } from "./ListGrid.tsx";
import { objectsOf } from "./model.ts";
import { keyOf, namesToSend } from "./naming.ts";
import { neededBy, wayBetween } from "./needs.ts";
import { pathTo, pathToModule } from "./place.ts";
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

const descriptionProperties = (tenant: TenantAccess, readOnly: boolean): Property[] =>
  languagesOf(tenant).map((language, index) => ({
    key: DESCRIPTIONS + language,
    label: index === 0 ? t.modules.description : t.modules.descriptionIn(languageName(language)),
    group: index === 0 ? "general" : "translations",
    type: "text",
    multiline: true,
    readOnly,
  }));

interface Needable {
  key: string;
  name: string;
  /** Its objects. */
  detail: string;
  to: string;
  /** Why it cannot be needed, if it cannot. */
  refused: string | undefined;
}

/** What a module can need: the blocks of the CRM, then the other modules. */
function needable({ structure, modules }: Props, module?: OwnModule): Needable[] {
  const blocks = structure.blocks.flatMap(({ key, names }): Needable[] => {
    const objects = objectsOf(structure).filter(({ block }) => block === key);
    if (objects.length === 0) return [];
    const detail = objects.map((table) => ownName(table.names)).join(", ");
    return [
      { key, name: ownName(names), detail, to: pathTo(objects[0]!.object), refused: undefined },
    ];
  });
  const others = modules
    .filter(({ key }) => key !== module?.key)
    .map(({ key, labels }): Needable => {
      const way = module && wayBetween(modules, key, module.key);
      return {
        key,
        name: named(labels),
        detail:
          objectsOf(structure)
            .filter(({ block }) => block === key)
            .map((table) => ownName(table.names))
            .join(", ") || t.modules.noObjectYet,
        to: pathToModule(key),
        refused: way
          ? t.reasons.module_circle({ path: way.map((one) => one.labels) })
          : undefined,
      };
    });
  return [...blocks, ...others.toSorted((a, b) => a.name.localeCompare(b.name, culture))];
}

const needProperties = (all: Needable[], needs: string[]): Property[] =>
  all.map(({ key, name, detail, refused }) => ({
    key: NEEDS + key,
    label: name,
    group: "needs",
    type: "check",
    detail,
    // One that is ticked can always be unticked.
    ...(refused && !needs.includes(key) && { disabled: true, help: refused }),
  }));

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

const GENERAL = (): Group => ({ key: "general", label: t.objects.general });
const NEEDED = (): Group => ({ key: "needs", label: t.modules.needs, help: t.modules.needsHelp });

/** Modules to open. */
function useRows(): (key: string, label: string, items: Omit<Needable, "refused">[]) => Group {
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

/**
 * What a module needs, and nothing else, for a field that misses an object: goes back to it,
 * with what was typed there.
 */
export function NeedsGrid({
  structure,
  modules,
  module,
  typing,
}: Props & { module: OwnModule; typing: NonNullable<Arrival["typing"]> }) {
  const { api } = useTenant();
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
    (input: ModuleUpdate) => api("PUT", `/schemas/modules/${module.key}`, input),
    () => back({ notice: t.links.modulesSaved, typing: { ...typing, changed: true } }),
  );
  const properties = lock
    ? []
    : needProperties(needable({ structure, modules }, module), module.needs);
  return (
    <>
      <Grid
        form={toSave}
        subject={`${module.key} needs${lock ? " locked" : ""}`}
        kind={named(labels)}
        title={t.links.chooseModules}
        lock={lock?.why}
        groups={lock ? [] : [NEEDED()]}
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
                <Button type="submit" primary busy={save.isPending}>
                  {t.links.saveAndReturn}
                </Button>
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

/** A module that the tenant made: its key never changes. */
export function ModuleGrid({
  structure,
  modules,
  module,
  schemas,
  lists,
}: Props & { module: OwnModule; schemas: ExtendedSchema[]; lists: ValueList[] }) {
  const { tenant, production, path, api } = useTenant();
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
    (input: ModuleUpdate) => api("PUT", `/schemas/modules/${module.key}`, input),
    () => {
      setTyped(null);
      setDone(t.objects.saved);
    },
  );
  const all = needable({ structure, modules }, module);
  const properties: Property[] = [
    ...nameProperties(tenant, locked),
    { ...READ_ONLY, key: "key", label: t.objects.key },
    ...descriptionProperties(tenant, locked),
    ...(locked ? [] : needProperties(all, needs)),
  ];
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
          GENERAL(),
          locked
            ? rows("needs", t.modules.needs, all.filter(({ key }) => needs.includes(key)))
            : NEEDED(),
          ...(needs.length > 0
            ? [itsUses(usesOf(structure, schemas, lists, module), (to) => void navigate(path(to)))]
            : []),
          rows("neededBy", t.modules.neededBy, all.filter(({ key }) => usedBy.includes(key))),
          ...translations(tenant),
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
              <Button type="submit" primary busy={save.isPending} idle={!typed}>
                {t.common.save}
              </Button>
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

export function NewModuleGrid({ structure, modules }: Props) {
  const { tenant, production, path, api } = useTenant();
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
      return api<OwnModule>("POST", "/schemas/modules", input);
    },
    (module) => {
      leaving.release();
      goTo(pathToModule(module.key), { notice: t.modules.created });
    },
  );
  const properties: Property[] = lock
    ? []
    : [
        ...newNameProperties(tenant, false),
        { ...READ_ONLY, key: "key", label: t.objects.key, help: t.objects.keyHelp },
        ...descriptionProperties(tenant, false),
        ...needProperties(needable({ structure, modules }), draft.needs),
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
        subject={lock ? "new locked" : "new"}
        kind={
          production ? t.modules.testEnvironment(tenant.name) : t.modules.oneOf(tenant.name)
        }
        title={t.modules.add}
        lock={lock?.why}
        groups={lock ? [] : [GENERAL(), NEEDED(), ...translations(tenant)]}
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
