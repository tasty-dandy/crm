/** Setting an outside service in « Modules »: the method that it calls, and its scripts. */
import { useRef, useState } from "react";
import { Link, Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { Action } from "../../api/types/Action.ts";
import type { ExternalContract } from "../../api/types/ExternalContract.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { ServiceAction } from "../../api/types/ServiceAction.ts";
import type { ServiceDraft } from "../../api/types/ServiceDraft.ts";
import type { ServiceEffect } from "../../api/types/ServiceEffect.ts";
import type { ServiceInput } from "../../api/types/ServiceInput.ts";
import type { Services } from "../../api/types/Services.ts";
import type { ServiceTrial } from "../../api/types/ServiceTrial.ts";
import type { ServiceTry } from "../../api/types/ServiceTry.ts";
import type { ServiceView } from "../../api/types/ServiceView.ts";
import type { Usage } from "../../api/types/Usage.ts";
import { ApiError } from "../../api/error.ts";
import { languagesOf } from "../../core/languages.ts";
import { useOrigin } from "../../core/origin.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { Uses } from "../../core/Uses.tsx";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Property, Value } from "../../property-grid/index.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { useTyping } from "../../ui/typing.ts";
import { objectKeyFor } from "../schemas/keys.ts";
import {
  Deletion,
  Grid,
  LABELS,
  nameProperties,
  nameValues,
  newNameProperties,
  newTranslations,
  renamed,
  translations,
} from "../schemas/objects/Grid.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { READ_ONLY } from "../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { keyOf, namesToSend } from "../schemas/objects/naming.ts";
import { pathToModule } from "../schemas/objects/place.ts";
import { type Arrival, useDeleting } from "../schemas/objects/scope.ts";
import { sorted } from "../widgets/arrange/editor.ts";
import { Others } from "../widgets/arrange/grids.tsx";
import { type Building, useBuilding } from "../widgets/arrange/queries.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { useSchemas } from "../schemas/queries.ts";
import { CONTRACT, contractPath, servicePath } from "./address.ts";
import { contractChoices, NONE, objectChoices, recordOf } from "./choices.ts";
import { accessOf } from "./contracts/methods.ts";
import { useExternalContract, useExternalContracts, useExternalMethod } from "./contracts/queries.ts";
import { definitionOf, fieldsIn, type ServiceSettings, settingsOf, startedWith } from "./draft.ts";
import { type Chosen, NewSteps } from "./NewSteps.tsx";
import { Expected, Given } from "./parts.tsx";
import { fullName, SERVICES, serviceAddress, useService, useServiceChange, useServiceList } from "./queries.ts";
import { Trial } from "./Trial.tsx";
import "../widgets/settings.css";
import "../widgets/build/build.css";
import "./services.css";

export function NewService() {
  const [params] = useSearchParams();
  const { data, error, refetch } = useBuilding();
  const services = useServiceList();
  const contracts = useExternalContracts();
  const [chosen, setChosen] = useState<Chosen | null>(null);
  if (!data || !services.data || !contracts.data) {
    const failed = error ?? services.error ?? contracts.error;
    const again = () => void Promise.all([refetch(), services.refetch(), contracts.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  const module = data.modules.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  const all = contracts.data.contracts;
  if (!chosen) {
    return <NewSteps data={data} module={module} contracts={all} first={params.get(CONTRACT)} onChosen={setChosen} />;
  }
  return (
    <Editing
      key={module.key}
      data={data}
      module={module}
      contracts={all}
      list={services.data}
      service={null}
      start={startedWith(chosen)}
    />
  );
}

export function EditService() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const { data, error, refetch } = useBuilding();
  const service = useService(id);
  const services = useServiceList();
  const contracts = useExternalContracts();
  const [round, setRound] = useState(0);
  const failed = error ?? service.error ?? services.error ?? contracts.error;
  if (service.error instanceof ApiError && service.error.status === 404) {
    // Someone may have deleted it.
    return <Navigate to={path("objets")} replace />;
  }
  if (!data || !services.data || !contracts.data || !service.data || !service.isFetchedAfterMount) {
    const again = () =>
      void Promise.all([refetch(), service.refetch(), services.refetch(), contracts.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  const module = data.modules.find(({ key }) => key === service.data.module);
  if (!module) return <UnknownPage />;
  return (
    <Editing
      key={`${id} ${round}`}
      data={data}
      module={module}
      contracts={contracts.data.contracts}
      list={services.data}
      service={service.data}
      start={settingsOf(service.data)}
      again={async () => {
        await service.refetch();
        setRound(round + 1);
      }}
    />
  );
}

type Question =
  | { type: "used" | "needed"; by: Usage[] }
  | { type: "conflict" };

const actionOf = (service: ServiceView, key: ServiceAction): Action<ServiceAction> =>
  service.actions.find((one) => one.key === key)!;

function Editing({
  data,
  module,
  contracts,
  list,
  service,
  start,
  again,
}: {
  data: Building;
  module: OwnModule;
  /** Those of every module. */
  contracts: ExternalContract[];
  list: Services;
  /** `null` for a new one. Read again when its key or its failures change. */
  service: ServiceView | null;
  /** What it opens with. */
  start: ServiceSettings;
  again?: () => Promise<void>;
}) {
  const { tenant, production, can, path } = useTenant();
  const { state, pathname } = useLocation();
  const [own] = languagesOf(tenant);
  const copy = production !== null;
  const origin = useOrigin();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  // What an environment has for it is not a setting: no batch is needed.
  const equips = can("schemas.write") && (copy ? can("schemas.create_modules") : tenant.is_admin);
  const [first, setFirst] = useState(start);
  const [settings, setSettings] = useState(first);
  const [version, setVersion] = useState(service?.version ?? "");
  const [accessKey, setAccessKey] = useState<string | null>(null);
  const [question, setQuestion] = useState<Question | null>(null);
  const [asksDelete, setAsksDelete] = useDeleting();
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const changed = service === null || JSON.stringify(settings) !== JSON.stringify(first);
  const schemas = useSchemas().data ?? [];
  const contract = contracts.find((one) => fullName(one) === settings.contract);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed || Boolean(accessKey), toSave);
  const key = service?.key ?? keyOf(settings.labels, [], objectKeyFor);
  const name = named(settings.labels) || t.services.create;
  usePageTitle(name);

  const change = (more: Partial<ServiceSettings>) => {
    setSettings((now) => ({ ...now, ...more }));
    setDone(null);
    if (save.error) save.reset();
  };

  const changing = service && actionOf(service, "change");
  const deleting = service && actionOf(service, "delete");
  const settingLive = service && actionOf(service, "set_live");
  const { sends, keeps } = useTyping(settings, setSettings, setFirst);
  const keyTyping = useTyping(accessKey, setAccessKey);
  const save = useServiceChange<boolean, { saved: ServiceView; refused: boolean }>(
    async ({ api, perform }, confirmed) => {
      sends(settings);
      keyTyping.sends(accessKey);
      const input: ServiceInput = {
        module: module.key,
        key,
        labels: service ? settings.labels : namesToSend(tenant, settings.labels, LABELS),
        definition: definitionOf(settings, (one, field) =>
          one.key === null ? namesToSend(tenant, one.labels, field) : one.labels,
        ),
        ...(confirmed && { confirmed }),
      };
      const saved = service
        ? await perform<ServiceView>(
            changing!,
            "PUT",
            `${serviceAddress(service.id)}?${new URLSearchParams({ version })}`,
            input,
          )
        : await perform<ServiceView>(list.add, "POST", SERVICES, input);
      if (!accessKey || !saved.takes_key) return { saved, refused: false };
      // The service is there: its key can be typed again.
      const refused = await api("PUT", `${serviceAddress(saved.id)}/key`, { access_key: accessKey })
        .then(() => false)
        .catch(() => true);
      return { saved, refused };
    },
    {
      onSaved: () => {
        if (!service) unsaved.release();
      },
      onDone: ({ saved, refused }) => {
        const told = refused ? t.services.keyNotSaved : null;
        if (!service) {
          const arrival: Arrival = { notice: told ?? t.services.created };
          return unsaved.leave(path(servicePath(saved.id)), { replace: true, state: arrival });
        }
        // One that was typed since is still to be given.
        const whole = [keeps(settingsOf(saved)), keyTyping.keeps(null)].every(Boolean);
        setVersion(saved.version);
        setQuestion(null);
        setDone(told ?? (whole ? t.services.saved : null));
      },
    },
  );
  const send = (confirmed: boolean) =>
    save.mutate(confirmed, {
      onError: (error) => {
        const reason = error instanceof ApiError ? error.reason : null;
        setQuestion(
          reason?.reason === "service_in_use"
            ? { type: "used", by: reason.used_by }
            : reason?.reason === "service_needed"
              ? { type: "needed", by: reason.used_by }
              : reason?.reason === "service_changed"
                ? { type: "conflict" }
                : null,
        );
      },
    });
  const remove = useServiceChange<void>(
    ({ perform }) => perform(deleting!, "DELETE", serviceAddress(service!.id)),
    {
    onSaved: unsaved.release,
      onDone: () => unsaved.leave(path(pathToModule(module.key)), { replace: true }),
    },
  );
  const giveKey = useServiceChange<string>(
    ({ api }, access_key) => {
      keyTyping.sends(access_key);
      return api("PUT", `${serviceAddress(service!.id)}/key`, { access_key });
    },
    {
      onDone: () => {
        setDone(keyTyping.keeps(null) ? t.services.keySaved : null);
      },
    },
  );
  const setLive = useServiceChange<boolean>(({ perform }, live) =>
    perform(settingLive!, "PUT", `${serviceAddress(service!.id)}/live`, { live }),
  );
  // As it is saved, how it goes is kept with it. Otherwise it is only tried.
  const isSaved = service !== null && !changed && !accessKey;
  const trying = isSaved
    ? { action: actionOf(service, "try"), address: `${serviceAddress(service.id)}/try`, body: (asked: ServiceTry) => asked }
    : {
        action: list.try_out,
        address: `${SERVICES}/try`,
        body: (asked: ServiceTry): ServiceDraft => ({
          module: module.key,
          ...(service && { service: service.id }),
          definition: definitionOf(settings, ({ labels }) => labels, own),
          ...(accessKey && { access_key: accessKey }),
          asked,
        }),
      };
  const attempt = useServiceChange<ServiceTry, ServiceTrial>(({ perform }, asked) =>
    perform(trying.action, "POST", trying.address, trying.body(asked)),
  );

  // A key only goes to the site that it was given for.
  const has = service !== null && service.access.key_at !== null && service.access.site === service.site;
  const opened = useExternalContract(contract?.id ?? null);
  const methods = opened.data?.methods ?? [];
  const known = opened.data && methods.some((one) => one.key === settings.method);
  const method = useExternalMethod(contract?.id ?? "", known ? settings.method : null, opened.data?.version ?? "");
  const view = known ? method.data : undefined;
  const access = view?.method.access ?? null;
  const takesKey = view ? access !== null && access.place.place !== "unknown" : (service?.takes_key ?? false);
  const object = settings.object === null ? null : recordOf(data, settings.object, schemas);
  // What the service called may have gone since, with another version of its contract.
  const gone = !contract || (opened.data !== undefined && !known);

  const properties: Property[] = [
    ...(service ? nameProperties(tenant, readOnly) : newNameProperties(tenant, readOnly)),
    { ...READ_ONLY, key: "key", label: t.objects.key, ...(!service && { help: t.objects.keyHelp }) },
    {
      key: "effect",
      label: t.services.effect,
      group: "call",
      type: "segmented",
      required: true,
      readOnly,
      choices: (["reads", "changes"] as ServiceEffect[]).map((value) => ({
        value,
        label: t.services.effects[value],
      })),
      help: t.services.effectHelp[settings.effect],
    },
    {
      key: "definition.object",
      label: t.services.object,
      group: "general",
      type: "choice",
      readOnly,
      choices: objectChoices(data, module),
      help: t.services.objectHelp,
    },
    {
      key: "definition.contract",
      label: t.services.contract,
      group: "call",
      type: "choice",
      required: true,
      readOnly,
      choices: contractChoices(data, module, contracts),
    },
    {
      key: "definition.method",
      label: t.contracts.method,
      group: "call",
      type: "choice",
      required: true,
      readOnly,
      choices: methods.map(({ key: value, summary }) => ({
        value,
        label: summary ? `${value} · ${summary}` : value,
      })),
    },
    { ...READ_ONLY, key: "access", label: t.contracts.access, group: "access" },
    ...(takesKey && equips
      ? [
          {
            key: "access_key",
            label: t.services.accessKey,
            group: "access",
            type: "custom",
            help: t.services.keyHelp,
            render: ({ id, ...tied }) => {
              const { "aria-labelledby": _, ...described } = tied;
              return has && accessKey === null ? (
                <div id={id} className="row">
                  <span>{t.services.keyKept}</span>
                  <Button onClick={() => setAccessKey("")}>
                    {t.services.changeKey}
                  </Button>
                </div>
              ) : (
                <div className="stack tight">
                  <input
                    {...described}
                    id={id}
                    type="password"
                    className="pg-input"
                    autoComplete="new-password"
                    value={accessKey ?? ""}
                    onChange={({ target }) => {
                      setAccessKey(target.value);
                      setDone(null);
                      if (giveKey.error) giveKey.reset();
                    }}
                    onKeyDown={(event) => {
                      if (event.key !== "Enter" || !service || changed) return;
                      event.preventDefault();
                      if (accessKey) giveKey.mutate(accessKey);
                    }}
                  />
                  {service && !changed && (
                    <div className="row">
                      <Button
                        idle={!accessKey}
                        busy={giveKey.isPending}
                        onClick={() => accessKey && giveKey.mutate(accessKey)}
                      >
                        {t.services.saveKey}
                      </Button>
                      {has && (
                        <Button onClick={() => setAccessKey(null)}>{t.common.cancel}</Button>
                      )}
                    </div>
                  )}
                </div>
              );
            },
          } satisfies Property,
        ]
      : []),
    ...(service
      ? [
          {
            key: "used_by",
            label: t.services.usedBy,
            group: "uses",
            type: "custom",
            render: ({ id }) =>
              service.used_by.length > 0 ? (
                <div id={id}>
                  <Uses uses={service.used_by} />
                </div>
              ) : (
                <span id={id} className="muted">
                  {t.services.unused}
                </span>
              ),
          } satisfies Property,
        ]
      : []),
  ];
  const values: Record<string, Value> = {
    ...nameValues(settings.labels),
    key: key || null,
    effect: settings.effect,
    "definition.object": settings.object,
    "definition.contract": settings.contract,
    "definition.method": settings.method,
    access: access ? accessOf(access) : t.contracts.noAccess,
  };

  function onChange(property: string, value: Value) {
    const labels = renamed(settings.labels, property, value);
    if (labels) return change({ labels });
    if (property === "effect") return change({ effect: value as ServiceEffect });
    if (property === "definition.object") return change({ object: value === NONE ? null : (value as string | null) });
    if (property === "definition.method") return change({ method: String(value ?? "") });
    if (property === "definition.contract" && value !== settings.contract) {
      // Two contracts may have a method with the same name.
      change({ contract: String(value ?? "") });
    }
  }

  // What is wrong is told where it is: here, beside, or where it was tried.
  const refusal = question === null ? save.error : null;
  const about = refusal instanceof ApiError ? refusal.field : null;
  const inside = about !== null && /^definition\.(inputs|parameters|body|keep)/.test(about);
  const refused: Record<string, string> = {
    ...(refusal && !inside && { [about ?? ""]: messageOf(refusal) }),
    ...(giveKey.error && { access_key: messageOf(giveKey.error) }),
    ...(setLive.error && { "": messageOf(setLive.error) }),
  };
  const { placed: errors, others } = sorted(refused, properties);
  if (inside) others.unshift(t.services.toFix);
  const parts = { settings, change, readOnly, error: refusal };

  const failure = service?.access.failure && textOf(service.access.failure);
  return (
    <>
      <Layout
        side={
          <ModuleSide structure={data.structure} modules={data.modules} module={module.key} />
        }
        path={pathname}
        grid={() => (
          <Grid
            form={toSave}
            subject={`${service?.id ?? "new"}${readOnly ? " locked" : ""}`}
            kind={t.services.kind(named(module.labels))}
            title={service ? name : t.services.create}
            lock={lock?.why}
            done={done}
            groups={[
              { key: "general", label: t.objects.general },
              ...(service ? translations(tenant) : newTranslations(tenant)),
              { key: "call", label: t.contracts.called },
              { key: "access", label: t.services.access },
              ...(service ? [{ key: "uses", label: t.services.uses }] : []),
            ]}
            properties={properties}
            values={values}
            errors={errors}
            onChange={onChange}
            {...(!readOnly && { onSubmit: () => !save.isPending && send(false) })}
            footer={
              lock ? (
                lock.action
              ) : (
                <>
                  <Others texts={others} />
                  {service ? (
                    <SaveButton changed={changed || Boolean(accessKey)} busy={save.isPending} />
                  ) : (
                    <Button type="submit" primary busy={save.isPending}>
                      {ownName(list.add.names)}
                    </Button>
                  )}
                  {service ? (
                    <Button danger onClick={() => setAsksDelete(true)}>
                      {t.common.delete}
                    </Button>
                  ) : (
                    <LinkButton to={path(origin ?? pathToModule(module.key))}>{t.common.cancel}</LinkButton>
                  )}
                </>
              )
            }
          />
        )}
      >
        <div className="building stack">
          {service?.stopped && (
            <p className="banner alert">
              <span>{t.services.stopped}</span>
            </p>
          )}
          {service && !service.has_key && (
            <p className="banner warm">
              <span>
                <strong>{t.services.noKeyHere}</strong> {t.services.noKeyHereHelp}
              </span>
            </p>
          )}
          {service && failure && (
            <p className="banner alert">
              <span>
                {service.access.failing_since
                  ? t.services.failing(failure, moment(service.access.failing_since))
                  : failure}
              </span>
            </p>
          )}
          <p className="service-method">
            <strong>{settings.method}</strong>{" "}
            {contract && (
              <span className="muted">
                {t.services.ofContract}{" "}
                <Link to={path(contractPath(contract.id))}>{t.services.quoted(contract.name)}</Link>
              </span>
            )}
          </p>
          {gone ? (
            <p className="banner alert">{t.services.methodGone}</p>
          ) : (
            (opened.error ?? method.error) && <ErrorNote error={opened.error ?? method.error} />
          )}
          {!view && !gone && !(opened.error ?? method.error) && <Loading />}
          {view &&
            (equips ? (
              <Trial
                {...parts}
                key={`${settings.contract} ${settings.method} ${settings.object}`}
                asking={trying}
                target={object && { table: object.table, name: object.name }}
                answer={fieldsIn(view.models, view.method.answer?.shape)}
                onCall={(asked) => attempt.mutateAsync(asked)}
                live={
                  copy && settings.effect === "changes"
                    ? {
                        on: setLive.isPending ? setLive.variables : (service?.access.live ?? false),
                        busy: setLive.isPending,
                        set: service ? (live) => setLive.mutate(live) : null,
                      }
                    : null
                }
              >
                {(told) => (
                  <>
                    <Expected {...parts} view={view} object={object} trouble={told?.trouble ?? null} />
                    <Given {...parts} />
                  </>
                )}
              </Trial>
            ) : (
              <>
                <Expected {...parts} view={view} object={object} trouble={null} />
                <Given {...parts} />
              </>
            ))}
        </div>
      </Layout>
      {(question?.type === "used" || question?.type === "needed") && (
        <Dialog
          title={question.type === "used" ? t.services.usedTitle : t.services.neededTitle}
          onClose={() => setQuestion(null)}
        >
          <Uses uses={question.by} />
          <p>{question.type === "used" ? t.services.usedHelp : t.services.neededHelp}</p>
          <div className="row">
            {question.type === "used" ? (
              <>
                <Button primary busy={save.isPending} onClick={() => send(true)}>
                  {t.services.saveAnyway}
                </Button>
                <Button onClick={() => setQuestion(null)}>{t.common.cancel}</Button>
              </>
            ) : (
              <Button onClick={() => setQuestion(null)}>{t.common.close}</Button>
            )}
          </div>
        </Dialog>
      )}
      {question?.type === "conflict" && again && (
        <Dialog title={messageOf(save.error)} onClose={() => setQuestion(null)}>
          <p>{t.arrange.changedHelp}</p>
          <div className="row">
            <Button primary onClick={() => void again()}>
              {t.arrange.seeTheirs}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.arrange.stay}</Button>
          </div>
        </Dialog>
      )}
      {asksDelete && (
        <Deletion
          name={name}
          what={ownName(deleting!.names)}
          off={deleting!.off}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setAsksDelete(false);
            remove.reset();
          }}
        >
          {t.services.unused}
        </Deletion>
      )}
      {unsaved.dialog}
    </>
  );
}
