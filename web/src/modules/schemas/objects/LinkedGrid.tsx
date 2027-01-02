/** The tables that the modules of the tenant link to an object, its own or one of the CRM. */
import { useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import { ApiError } from "../../../api/error.ts";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { LinkedTable } from "../../../api/types/LinkedTable.ts";
import type { LinkedTableInput } from "../../../api/types/LinkedTableInput.ts";
import type { LinkedTableUpdate } from "../../../api/types/LinkedTableUpdate.ts";
import type { SpecializationConcerned } from "../../../api/types/SpecializationConcerned.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import { useAction } from "../../../api/useAction.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, Dialog, ErrorNote, LinkButton, useUnsavedChanges, SaveButton } from "../../../ui/controls.tsx";
import { useTyped } from "../../../ui/typing.ts";
import { useFillGroup } from "../../services/FillGroup.tsx";
import { useGuards } from "../../guards/queries.ts";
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
import { useResumed } from "./linkGuards.ts";
import { addedFields, countOf, inText, hostOf, nativeFields, ownerOf } from "./model.ts";
import { useModuleLock } from "./ModuleGrid.tsx";
import { keyOf, namesToSend } from "./naming.ts";
import { neededBy } from "./needs.ts";
import { groupsIn, propertyOf } from "./parameters.ts";
import { newModulePath, pathTo, pathToModule, type Place } from "./place.ts";
import { useTableDeletion } from "./queries.ts";
import { AskedRemoval } from "./Removal.tsx";
import { type Arrival, useObject } from "./scope.ts";
import { useSpecializationGuard } from "./specializationGuard.ts";
import { TableActions } from "./TableActions.tsx";
import { archivedGroup, linksGroup, rulesGroup } from "./TableGrid.tsx";

interface LinkedProps {
  table: StructureTable;
  linked: LinkedTable;
  module: OwnModule;
}

interface Draft {
  labels: Labels;
  guard: string | null;
  own_rights: boolean;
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
  const { path, perform, api } = useTenant();
  const { scope, open } = useObject();
  const deletion = useTableDeletion(scope.main.block, table.key);
  const navigate = useNavigate();
  const { state } = useLocation();
  const lock = useModuleLock();
  const locked = lock !== null;
  const place: Place = { kind: "table", table: table.key };
  const resumed = useResumed<Draft>(place);
  const { labels: savedLabels, guard: known, own_rights } = linked;
  const { typed, draft, setTyped, sends, keeps } = useTyped<Draft>(
    { labels: savedLabels, guard: known, own_rights },
    resumed,
  );
  /** How many records would no longer have it, once it is told. */
  const [asking, setAsking] = useState<{ input: LinkedTableUpdate; records: number } | null>(null);
  /** What was refused until someone agrees. */
  const sent = useRef<LinkedTableUpdate | null>(null);
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const specialized = linked.kind === "specialization";
  const { labels } = draft;
  function change(changes: Partial<Draft>) {
    setTyped({ ...draft, ...changes });
    setDone(null);
  }
  useNamedElsewhere(linked.labels, (labels) =>
    setTyped((now) => now && { ...now, labels: labels(now.labels) }),
  );
  const owner = ownerOf(scope, table) ?? scope.main;
  const host = hostOf(scope, table);
  const of = host ?? owner;
  const save = useSchemaChange(
    (input: LinkedTableUpdate) => {
      sent.current = input;
      const { confirmed: _, ...draft } = input;
      sends({ ...draft, own_rights: draft.own_rights ?? own_rights });
      return perform(
        form.action,
        "PUT",
        `/schemas/modules/${module.key}/linked_tables/${linked.object}/${linked.key}`,
        input,
      );
    },
    () => {
      setAsking(null);
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  /** With another guard, some records may no longer have it: someone agrees first. */
  const ask = useAction({
    mutationFn: async (input: LinkedTableUpdate) => {
      if (input.guard === linked.guard) return { input, records: 0 };
      const query = new URLSearchParams({
        key: linked.key,
        ...(input.guard && { guard: input.guard }),
      });
      const { leaving: records } = await api<SpecializationConcerned>(
        "GET",
        `/schemas/specializations/${linked.host ?? linked.object}/concerned?${query}`,
      );
      return { input, records };
    },
    onSuccess(told) {
      if (told.records > 0) setAsking(told);
      else save.mutate(told.input);
    },
  });
  const guard = useSpecializationGuard({
    place,
    from: named(labels),
    of,
    specialization: specialized ? linked.key : undefined,
    asked: guardOf(form, locked),
    draft,
    changed: typed !== null,
    change: (guard) => change({ guard }),
    locked,
    leaving,
  });
  const former = useGuards().data?.find(({ key }) => key === linked.guard);
  const busy = save.isPending || ask.isPending;
  const error = ask.error ?? save.error;
  const following = consequencesOf(save.error);
  const fill = useFillGroup(table);
  const rules = useDuplicateRules().data;
  const properties: Property[] = [
    ...fill.properties,
    ...othersOf(form, locked),
    ...(guard.property ? [guard.property] : []),
    { ...READ_ONLY, key: "standard", label: t.objects.standard },
    {
      ...READ_ONLY,
      key: "object",
      label: t.objects.object,
      onOpen: () => open({ kind: "table", table: owner.key }),
    },
    ...(host
      ? [
          {
            ...READ_ONLY,
            key: "host",
            label: host.kind === "relation" ? t.objects.link : t.objects.part,
            onOpen: () => open(placeOfHost(host)),
          },
        ]
      : []),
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
        kind={specialized ? t.linked.specializationOf(ownName(of.one)) : t.objects.part}
        title={named(linked.labels)}
        lock={lock?.why}
        done={done}
        groups={[
          ...groupsIn(form, "general"),
          ...groupsIn(form, "conditions"),
          ...groupsIn(form, "rights"),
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
          standard: specialized ? t.linked.specialization : t.objects.part,
          guard: guard.value,
          own_rights: draft.own_rights,
          object: ownName(owner.one),
          host: host ? ownName(host.names) : null,
          module: named(module.labels),
          // The server refuses a table whose changes are not kept.
          history: true,
          native: nativeFields(scope, table).length,
          added: addedFields(scope, table).length,
        }}
        onChange={(key, value) => {
          if (key === "own_rights") change({ own_rights: value === true });
          else change({ labels: renamed(labels, key, value) ?? labels });
        }}
        errors={errorsOf(following ? null : error, properties)}
        {...(!locked && { onSubmit: () => !busy && ask.mutate(draft) })}
        actions={<TableActions table={table.key} />}
        footer={
          lock ? (
            lock.action
          ) : (
            <>
              <OtherError error={asking || following ? null : error} properties={properties} />
              <SaveButton changed={typed !== null} busy={busy} />
            </>
          )
        }
      />
      {following && (
        <Dialog title={t.linked.followsAgain} onClose={save.reset}>
          <p>{named(following)}</p>
          <div className="row">
            <Button
              primary
              busy={save.isPending}
              onClick={() => save.mutate({ ...draft, ...sent.current, confirmed: true })}
            >
              {t.linked.followAnyway}
            </Button>
            <Button onClick={save.reset}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {asking && !following && (
        <Dialog
          title={
            former
              ? t.linked.changingGuard(named(former.labels))
              : t.guards.changeUsed(named(linked.labels))
          }
          onClose={() => setAsking(null)}
        >
          <p>
            {t.linked.leaving(
              countOf(asking.records, of),
              named(linked.labels),
              asking.records === 1,
            )}
          </p>
          <ErrorNote error={save.error} />
          <div className="row">
            <Button primary busy={save.isPending} onClick={() => save.mutate(asking.input)}>
              {t.common.save}
            </Button>
            <Button onClick={() => setAsking(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {!lock && (
        <AskedRemoval
          action={deletion}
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

/** What changes for the roles once it follows the rights of the record again. */
function consequencesOf(error: unknown): Labels | null {
  const reason = error instanceof ApiError ? error.reason : null;
  return reason?.reason === "follows_again" ? reason.consequences : null;
}

/** A link has its own place in the diagram. */
const placeOfHost = ({ kind, key }: StructureTable): Place =>
  kind === "relation" ? { kind: "link", link: key } : { kind: "table", table: key };

const isGuard = ({ key }: { key: string }) => key === "guard";

/** As the server tells it: only a specialization has one. */
function guardOf({ parameters }: ActionForm, locked = false): Property | undefined {
  const asked = parameters.find(isGuard);
  return asked && propertyOf(asked, locked);
}

const othersOf = ({ parameters }: ActionForm, locked = false) =>
  parameters.filter((one) => !isGuard(one)).map((one) => propertyOf(one, locked));

/** Another one, for the object on the screen. */
export function NewLinkedGrid({
  modules,
  specialization = false,
  host,
}: {
  modules: OwnModule[];
  /** What only some records have, instead of a table of lines. */
  specialization?: boolean;
  /** The table whose rows will have it, instead of the records of the object. */
  host?: StructureTable | undefined;
}) {
  const { path } = useTenant();
  const navigate = useNavigate();
  const { scope } = useObject();
  const { structure } = scope;
  const lock = useModuleLock();
  const main = (host && ownerOf(scope, host)) ?? scope.main;
  const of = host ?? main;
  const back: Place = host ? placeOfHost(host) : { kind: "table", table: main.key };
  const own = modules.find(({ key }) => key === of.block);
  // Never in another module of the tenant than that of the object.
  const homes = own
    ? [own]
    : neededBy(modules, main.block).toSorted((a, b) =>
        named(a.labels).localeCompare(named(b.labels), culture),
      );
  if (!lock && homes.length > 0) {
    return (
      <Asked
        path={`tables/${of.target}/new-${specialization ? "specialization" : "linked-table"}`}
      >
        {(form) => (
          <New
            only={homes.length === 1 ? homes[0]!.key : null}
            form={form}
            specialization={specialization}
            main={main}
            host={host}
            back={back}
          />
        )}
      </Asked>
    );
  }
  const block = structure.blocks.find(({ key }) => key === main.block);
  const needed = block ? ownName(block.names) : main.block;
  const noModule = specialization ? t.linked.noModuleForIt(needed) : t.linked.noModule(needed);
  return (
    <Grid
      subject="new table locked"
      kind={ownName(of.one)}
      title={specialization ? t.linked.newSpecialization : t.linked.newTable}
      lock={lock?.why ?? noModule}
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
          <CancelButton to={back} />
        </>
      }
    />
  );
}

interface NewDraft extends Draft {
  module: string | null;
}

/** `only`: the module where it will be, when there is no other. */
function New({
  only,
  form,
  specialization,
  main,
  host,
  back,
}: {
  only: string | null;
  form: ActionForm;
  specialization: boolean;
  /** The object. */
  main: StructureTable;
  host: StructureTable | undefined;
  /** Where it is asked for. */
  back: Place;
}) {
  const { tenant, perform } = useTenant();
  const of = host ?? main;
  const place: Place = host
    ? { kind: "newRowSpecialization", table: host.key }
    : { kind: specialization ? "newSpecialization" : "newTable" };
  const resumed = useResumed<NewDraft>(place);
  const [typed, setTyped] = useState(resumed);
  const draft = typed ?? { labels: {}, module: only, guard: null, own_rights: false };
  const { labels, module } = draft;
  const change = (changes: Partial<NewDraft>) => setTyped({ ...draft, ...changes });
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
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
        kind: specialization ? "specialization" : "lines",
        guard: draft.guard,
        own_rights: draft.own_rights,
        host: host?.target ?? null,
      };
      if (!module) throw new ApiError(422, "invalid", "module", { reason: "required" });
      return perform<LinkedTable>(form.action, "POST", `/schemas/modules/${module}/linked_tables`, input);
    },
    ({ table }) => {
      leaving.release();
      goTo(pathTo(main.object, { kind: "table", table }), {
        notice: specialization ? t.linked.specializationCreated : t.linked.created,
      });
    },
  );
  const guard = useSpecializationGuard({
    place,
    from: named(labels) || t.linked.newSpecialization,
    of,
    specialization: specialization ? null : undefined,
    asked: guardOf(form),
    draft,
    changed: typed !== null,
    change: (guard) => change({ guard }),
    locked: false,
    leaving,
  });
  const supplied = { ...READ_ONLY, group: "supplied", multiline: true };
  const properties: Property[] = [
    ...othersOf(form),
    ...(guard.property ? [guard.property] : []),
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
        kind={ownName(of.one)}
        title={specialization ? t.linked.newSpecialization : t.linked.newTable}
        groups={[
          ...groupsIn(form, "general"),
          ...groupsIn(form, "conditions"),
          ...groupsIn(form, "rights"),
          { key: "supplied", label: t.modules.supplied },
          ...groupsIn(form, "translations"),
        ]}
        properties={properties}
        values={{
          ...nameValues(labels),
          key,
          module,
          own_rights: draft.own_rights,
          fields: specialization ? t.linked.noSuppliedField : t.linked.suppliedFields(one),
          history: t.linked.suppliedHistory(one),
        }}
        onChange={(property, value) => {
          if (property === "module") change({ module: value === null ? null : String(value) });
          else if (property === "own_rights") change({ own_rights: value === true });
          else change({ labels: renamed(labels, property, value) ?? labels });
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
              {specialization ? t.linked.createSpecialization : t.linked.createTable}
            </Button>
            <CancelButton to={back} />
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}
