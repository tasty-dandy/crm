/** Setting an outside service in « Modules »: what it is given, what is sent, what is kept. */
import { useRef, useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { KeyPlace } from "../../api/types/KeyPlace.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { ServiceEffect } from "../../api/types/ServiceEffect.ts";
import type { ServiceInput } from "../../api/types/ServiceInput.ts";
import type { ServiceTrial } from "../../api/types/ServiceTrial.ts";
import type { ServiceView } from "../../api/types/ServiceView.ts";
import type { Usage } from "../../api/types/Usage.ts";
import { ApiError } from "../../api/error.ts";
import { languagesOf } from "../../core/languages.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { Uses } from "../../core/Uses.tsx";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Property, Value } from "../../property-grid/index.ts";
import {
  Button,
  Dialog,
  LinkButton,
  LoadFailure,
  Loading,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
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
import { ItsObjects, Layout, Side } from "../schemas/objects/Layout.tsx";
import { READ_ONLY } from "../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { keyOf, namesToSend } from "../schemas/objects/naming.ts";
import { pathToModule } from "../schemas/objects/place.ts";
import type { Arrival } from "../schemas/objects/scope.ts";
import { sorted } from "../widgets/arrange/editor.ts";
import { Others } from "../widgets/arrange/grids.tsx";
import { type Building, useBuilding } from "../widgets/arrange/queries.ts";
import { ItsWidgets } from "../widgets/build/ItsWidgets.tsx";
import { ItsForms } from "../widgets/forms/ItsForms.tsx";
import { MODULE } from "../widgets/roundTrip.ts";
import { servicePath } from "./address.ts";
import { definitionOf, EMPTY, outputFrom, type ServiceSettings, settingsOf, siteOf } from "./draft.ts";
import { ItsServices } from "./ItsServices.tsx";
import { ItsEvents } from "../events/ItsEvents.tsx";
import { ItsWorkflows } from "../workflows/ItsWorkflows.tsx";
import { Given, Kept, SentCard } from "./parts.tsx";
import { SERVICES, serviceAddress, useService, useServiceChange } from "./queries.ts";
import { Trial } from "./Trial.tsx";
import "../widgets/build/build.css";
import "./services.css";

export function NewService() {
  const [params] = useSearchParams();
  const { data, error, refetch } = useBuilding();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const module = data.modules.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  return <Editing key={module.key} data={data} module={module} service={null} />;
}

export function EditService() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const { data, error, refetch } = useBuilding();
  const service = useService(id);
  const [round, setRound] = useState(0);
  const failed = error ?? service.error;
  if (service.error instanceof ApiError && service.error.status === 404) {
    // Someone may have deleted it.
    return <Navigate to={path("objets")} replace />;
  }
  if (!data || !service.data || !service.isFetchedAfterMount) {
    const again = () => void Promise.all([refetch(), service.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  const module = data.modules.find(({ key }) => key === service.data.module);
  if (!module) return <UnknownPage />;
  return (
    <Editing
      key={`${id} ${round}`}
      data={data}
      module={module}
      service={service.data}
      again={async () => {
        await service.refetch();
        setRound(round + 1);
      }}
    />
  );
}

type Question =
  | { type: "used" | "needed"; by: Usage[] }
  | { type: "conflict" }
  | { type: "delete" };

const KEY_PLACES: KeyPlace[] = ["bearer", "header", "query"];
const NONE = "none";

function Editing({
  data,
  module,
  service,
  again,
}: {
  data: Building;
  module: OwnModule;
  /** `null` for a new one. Read again when its key or its failures change. */
  service: ServiceView | null;
  again?: () => Promise<void>;
}) {
  const { tenant, production, can, path } = useTenant();
  const { state, pathname } = useLocation();
  const [own] = languagesOf(tenant);
  const copy = production !== null;
  const lock = useModuleLock();
  const readOnly = lock !== null;
  // What an environment has for it is not a setting: no batch is needed.
  const equips = can("schemas.write") && (copy ? can("schemas.create_modules") : tenant.is_admin);
  const [first, setFirst] = useState<ServiceSettings>(() =>
    service ? settingsOf(service) : EMPTY,
  );
  const [settings, setSettings] = useState(first);
  const [version, setVersion] = useState(service?.version ?? "");
  const [accessKey, setAccessKey] = useState<string | null>(null);
  const [question, setQuestion] = useState<Question | null>(null);
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const [trial, setTrial] = useState<ServiceTrial | null>(null);
  const changed = JSON.stringify(settings) !== JSON.stringify(first);
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed || Boolean(accessKey), toSave);
  const key = service?.key ?? keyOf(settings.labels, [], objectKeyFor);
  const name = named(settings.labels) || t.services.create;
  usePageTitle(name);

  const change = (more: Partial<ServiceSettings>) => {
    setSettings((now) => ({ ...now, ...more }));
    setDone(null);
    if (save.error) save.reset();
    if (attempt.error) attempt.reset();
  };

  const save = useServiceChange<boolean, { saved: ServiceView; refused: boolean }>(
    async (api, confirmed) => {
      const input: ServiceInput = {
        module: module.key,
        key,
        labels: service ? settings.labels : namesToSend(tenant, settings.labels, LABELS),
        definition: definitionOf(settings, (part, field) =>
          part.key === null ? namesToSend(tenant, part.labels, field) : part.labels,
        ),
        ...(confirmed && { confirmed }),
      };
      const saved = service
        ? await api<ServiceView>(
            "PUT",
            `${serviceAddress(service.id)}?${new URLSearchParams({ version })}`,
            input,
          )
        : await api<ServiceView>("POST", SERVICES, input);
      if (!accessKey || !settings.access) return { saved, refused: false };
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
        const next = settingsOf(saved);
        setFirst(next);
        setSettings(next);
        setVersion(saved.version);
        setAccessKey(null);
        setQuestion(null);
        setDone(told ?? t.services.saved);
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
  const remove = useServiceChange<void>((api) => api("DELETE", serviceAddress(service!.id)), {
    onSaved: unsaved.release,
    onDone: () => unsaved.leave(path(pathToModule(module.key)), { replace: true }),
  });
  const giveKey = useServiceChange<string>(
    (api, access_key) => api("PUT", `${serviceAddress(service!.id)}/key`, { access_key }),
    {
      onDone: () => {
        setAccessKey(null);
        setTrial(null);
        setDone(t.services.keySaved);
      },
    },
  );
  const setLive = useServiceChange<boolean>(
    (api, live) => api("PUT", `${serviceAddress(service!.id)}/live`, { live }),
    { onDone: () => setTrial(null) },
  );
  // As it is saved, how it goes is kept with it. Otherwise it is only tried.
  const attempt = useServiceChange<Record<string, unknown>, ServiceTrial>(
    (api, inputs) =>
      service && !changed && !accessKey
        ? api("POST", `${serviceAddress(service.id)}/try`, inputs)
        : api("POST", `${SERVICES}/try`, {
            ...(service && { service: service.id }),
            definition: definitionOf(settings, ({ labels }) => labels, own),
            ...(accessKey && { access_key: accessKey }),
            inputs,
          }),
    {
      onDone: (found) => {
        setTrial(found);
        // What leads to the results, until someone keeps something of them.
        if (!readOnly && settings.outputs.length === 0 && found.received.length > 0) {
          setSettings((now) => ({ ...now, rows: found.rows }));
        }
      },
    },
  );

  const { access } = settings;
  // A key only goes to the site that it was given for.
  const has =
    service !== null &&
    service.access.key_at !== null &&
    service.access.site === siteOf(settings.address);
  const properties: Property[] = [
    ...(service ? nameProperties(tenant, readOnly) : newNameProperties(tenant, readOnly)),
    { ...READ_ONLY, key: "key", label: t.objects.key, ...(!service && { help: t.objects.keyHelp }) },
    {
      key: "effect",
      label: t.services.effect,
      group: "general",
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
      key: "several",
      label: t.services.gives,
      group: "general",
      type: "segmented",
      required: true,
      readOnly,
      choices: [
        { value: "one", label: t.services.oneResult },
        { value: "several", label: t.services.severalResults },
      ],
    },
    {
      key: "place",
      label: t.services.keyPlace,
      group: "access",
      type: "choice",
      required: true,
      readOnly,
      choices: [
        { value: NONE, label: t.services.noKey },
        ...KEY_PLACES.map((value) => ({ value, label: t.services.keyPlaces[value] })),
      ],
    },
    ...(access && access.place !== "bearer"
      ? [
          {
            key: "definition.access.name",
            label: t.services.keyName[access.place],
            group: "access",
            type: "text",
            required: true,
            code: true,
            readOnly,
          } satisfies Property,
        ]
      : []),
    ...(access && equips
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
    several: settings.several ? "several" : "one",
    place: access?.place ?? NONE,
    "definition.access.name": access?.name ?? null,
  };

  function onChange(property: string, value: Value) {
    const labels = renamed(settings.labels, property, value);
    if (labels) return change({ labels });
    if (property === "effect") return change({ effect: value as ServiceEffect });
    if (property === "several") return change({ several: value === "several" });
    if (property === "place") {
      const place = value as KeyPlace | typeof NONE;
      if (place === NONE) setAccessKey(null);
      return change({
        access: place === NONE ? null : { place, name: place === "bearer" ? "" : (access?.name ?? "") },
      });
    }
    if (property === "definition.access.name" && access) {
      change({ access: { ...access, name: String(value ?? "") } });
    }
  }

  // What is wrong is told where it is: here, beside, or where it was tried.
  const refusal = question === null ? (save.error ?? attempt.error) : null;
  const about = refusal instanceof ApiError ? refusal.field : null;
  const inside = about !== null && /^definition\.(?!access)/.test(about);
  const tried = about !== null && about.startsWith("inputs.");
  const refused: Record<string, string> = {
    ...(refusal && !inside && !tried && { [about ?? ""]: messageOf(refusal) }),
    ...(giveKey.error && { access_key: messageOf(giveKey.error) }),
    ...(setLive.error && { "": messageOf(setLive.error) }),
  };
  const { placed: errors, others } = sorted(refused, properties);
  if (inside) others.unshift(t.services.toFix);
  const problem = (field: string) =>
    (inside || tried) && about === field ? messageOf(refusal) : null;
  const parts = { settings, change, readOnly, problem };

  const failure = service?.access.failure && textOf(service.access.failure);
  return (
    <>
      <Layout
        side={
          <Side structure={data.structure} modules={data.modules} module={module.key}>
            <ItsObjects
              structure={data.structure}
              modules={data.modules}
              module={module.key}
              current={null}
            />
            <ItsWidgets structure={data.structure} module={module.key} />
            <ItsForms module={module.key} />
            <ItsServices module={module.key} />
            <ItsWorkflows module={module.key} />
            <ItsEvents module={module.key} />
          </Side>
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
                  <Button type="submit" primary busy={save.isPending}>
                    {service ? t.common.save : t.services.submit}
                  </Button>
                  {service ? (
                    <Button onClick={() => setQuestion({ type: "delete" })}>
                      {t.common.delete}
                    </Button>
                  ) : (
                    <LinkButton to={path(pathToModule(module.key))}>{t.common.cancel}</LinkButton>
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
          <Given {...parts} />
          <SentCard {...parts} />
          <Kept
            {...parts}
            trial={trial}
            onKeep={(received) =>
              change({ outputs: [...settings.outputs, outputFrom(received, settings.outputs, own)] })
            }
          />
          {equips && (readOnly ? service !== null : true) && (
            <Trial
              settings={settings}
              trial={trial}
              // What it calls is only known once this is saved.
              busy={attempt.isPending || setLive.isPending}
              // Nothing is about a value: it is told here.
              error={attempt.error && !inside && !tried ? attempt.error : null}
              problem={problem}
              onTry={(inputs) => attempt.mutate(inputs)}
              live={
                copy && settings.effect === "changes"
                  ? {
                      on: setLive.isPending ? setLive.variables : (service?.access.live ?? false),
                      set: service ? (live) => setLive.mutate(live) : null,
                    }
                  : null
              }
            />
          )}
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
      {question?.type === "delete" && (
        <Deletion
          name={name}
          what={t.services.delete}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setQuestion(null);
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
