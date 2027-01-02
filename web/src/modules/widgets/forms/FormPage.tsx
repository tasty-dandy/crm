/** Writing a form in « Modules »: its code, its places, and what it may do. */
import { type ReactNode, useRef, useState } from "react";
import { Navigate, useLocation, useParams, useSearchParams } from "react-router";
import type { Action } from "../../../api/types/Action.ts";
import type { FormDetail } from "../../../api/types/FormDetail.ts";
import type { FormInput } from "../../../api/types/FormInput.ts";
import type { FormPlaceType } from "../../../api/types/FormPlaceType.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ModuleAction } from "../../../api/types/ModuleAction.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Service } from "../../../api/types/Service.ts";
import { ApiError } from "../../../api/error.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { Uses } from "../../../core/Uses.tsx";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import {
  Button,
  Dialog,
  LinkButton,
  LoadFailure,
  Loading,
  SaveButton,
  usePageTitle,
  useUnsavedChanges,
} from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { useTyping } from "../../../ui/typing.ts";
import { fullName, useServices } from "../../services/queries.ts";
import { objectKeyFor } from "../../schemas/keys.ts";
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
} from "../../schemas/objects/Grid.tsx";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";
import { keyOf, namesToSend } from "../../schemas/objects/naming.ts";
import { reachOf } from "../../schemas/objects/needs.ts";
import { pathToModule } from "../../schemas/objects/place.ts";
import { type Arrival, useDeleting } from "../../schemas/objects/scope.ts";
import { sorted } from "../arrange/editor.ts";
import { Others } from "../arrange/grids.tsx";
import { type Building, useBuilding, useWidgetChange } from "../arrange/queries.ts";
import { blockOf } from "../blocks.ts";
import { MODULE } from "../roundTrip.ts";
import { formPath } from "./address.ts";
import {
  type DraftPlace,
  fileOf,
  filesOf,
  type FormSettings,
  MAX_PLACES,
  placesOf,
  plugsFor,
  RIGHTS,
  settingsOf,
  STARTER,
  TYPES,
} from "./draft.ts";
import { FormFiles } from "./FormFiles.tsx";
import { FormTry } from "./FormTry.tsx";
import { formAddress, useAddForm, useForm, useFormPreview } from "./queries.ts";
import "../settings.css";
import "../arrange/arrange.css";
import "../build/build.css";
import "./forms.css";

export function NewForm() {
  const [params] = useSearchParams();
  const { data, error, refetch } = useBuilding();
  const adding = useAddForm();
  const failed = error ?? adding.error;
  if (!data || !adding.data) {
    const again = () => void Promise.all([refetch(), adding.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  const module = data.modules.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  return <Editing key={module.key} data={data} module={module} form={null} saving={adding.data} />;
}

export function EditForm() {
  const { id = "" } = useParams();
  const { path } = useTenant();
  const { data, error, refetch } = useBuilding();
  const form = useForm(id);
  const [round, setRound] = useState(0);
  const failed = error ?? form.error;
  if (form.error instanceof ApiError && form.error.status === 404) {
    // Someone may have deleted it.
    return <Navigate to={path("objets")} replace />;
  }
  if (!data || !form.data || !form.isFetchedAfterMount) {
    const again = () => void Promise.all([refetch(), form.refetch()]);
    return failed ? <LoadFailure error={failed} retry={again} /> : <Loading />;
  }
  const module = data.modules.find(({ key }) => key === form.data.module);
  if (!module) return <UnknownPage />;
  return (
    <Editing
      key={`${id} ${round}`}
      data={data}
      module={module}
      form={form.data}
      saving={form.data.actions[0]}
      again={async () => {
        await form.refetch();
        setRound(round + 1);
      }}
    />
  );
}

/** Two places that most drawings need, named in every language. */
const samples = (languages: string[]): DraftPlace[] => {
  const names = {
    label: { fr: "Étiquette", en: "Label", es: "Etiqueta", de: "Bezeichnung", it: "Etichetta" },
    value: { fr: "Valeur", en: "Value", es: "Valor", de: "Wert", it: "Valore" },
  };
  const of = (all: Labels) =>
    Object.fromEntries(
      Object.entries(all).filter(([language]) => language === "en" || languages.includes(language)),
    );
  return [
    { id: 0, key: null, labels: of(names.label), type: "text", required: true },
    { id: 1, key: null, labels: of(names.value), type: "number", required: true },
  ];
};

type Question =
  | { type: "places"; widgets: Extract<NonNullable<ApiError["reason"]>, { reason: "places_used" }>["widgets"] }
  | { type: "conflict"; by: string | null };

const PLACES = "places";
const RIGHT = "rights.";
const SERVICE = "services.";

function Editing({
  data,
  module,
  form,
  saving,
  again,
}: {
  data: Building;
  module: OwnModule;
  /** `null` for a new one. */
  form: FormDetail | null;
  /** What makes it, or what changes it. */
  saving: Action<ModuleAction>;
  again?: () => Promise<void>;
}) {
  const { tenant, path } = useTenant();
  const { state, pathname } = useLocation();
  const languages = languagesOf(tenant);
  const [own] = languages;
  const origin = useOrigin();
  const lock = useModuleLock();
  const readOnly = lock !== null;
  const [first, setFirst] = useState<FormSettings>(() =>
    form
      ? settingsOf(form)
      : { labels: {}, places: samples(languages), rights: [], services: [], main: STARTER, others: {} },
  );
  const [settings, setSettings] = useState(first);
  const [version, setVersion] = useState(form?.version ?? "");
  const [question, setQuestion] = useState<Question | null>(null);
  const [asksDelete, setAsksDelete] = useDeleting();
  const [done, setDone] = useState((state as Arrival | null)?.notice ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const changed = JSON.stringify(settings) !== JSON.stringify(first);
  const unsaved = useUnsavedChanges(changed, toSave);
  const key = form?.key ?? keyOf(settings.labels, [], objectKeyFor);
  const name = named(settings.labels) || t.forms.create;
  usePageTitle(name);
  const places = placesOf(settings.places);
  // Those of its module and of the modules that it needs, and any that it ticked.
  const reached = (useServices().data ?? []).filter(
    (one) =>
      reachOf(data.modules, module.key).includes(one.module) ||
      settings.services.includes(fullName(one)),
  );

  const change = (more: Partial<FormSettings>) => {
    setSettings((now) => ({ ...now, ...more }));
    setDone(null);
    if (save.error) save.reset();
  };
  const changePlace = (id: number, more: Partial<DraftPlace>) =>
    change({
      places: settings.places.map((place) => (place.id === id ? { ...place, ...more } : place)),
    });

  const { sends, keeps } = useTyping(settings, setSettings, setFirst);
  const save = useWidgetChange<boolean, FormDetail>(
    (_, confirmed, perform) => {
      sends(settings);
      const { labels, rights, services } = settings;
      const input: FormInput = {
        module: module.key,
        key,
        labels: form ? labels : namesToSend(tenant, labels, LABELS),
        places: places.map((place, index) => ({
          ...place,
          labels:
            settings.places[index]!.key === null
              ? namesToSend(tenant, place.labels, `${PLACES}[${index}].labels.`)
              : place.labels,
        })),
        rights,
        services,
        files: filesOf(key, settings),
        ...(confirmed && { confirmed }),
      };
      return form
        ? perform(saving, "PUT", `${formAddress(form.id)}?${new URLSearchParams({ version })}`, input)
        : perform(saving, "POST", "/widgets/forms", input);
    },
    {
      onSaved: () => {
        if (!form) unsaved.release();
      },
      onDone: (saved) => {
        if (!form) {
          const arrival: Arrival = { notice: t.forms.created };
          return unsaved.leave(path(formPath(saved.id)), { replace: true, state: arrival });
        }
        setVersion(saved.version);
        setQuestion(null);
        setDone(keeps(settingsOf(saved)) ? t.forms.saved : null);
      },
    },
  );
  const send = (confirmed: boolean) =>
    save.mutate(confirmed, {
      onError: (error) => {
        const reason = error instanceof ApiError ? error.reason : null;
        setQuestion(
          reason?.reason === "places_used"
            ? { type: "places", widgets: reason.widgets }
            : reason?.reason === "form_changed"
              ? { type: "conflict", by: reason.by }
              : null,
        );
      },
    });
  const deleting = form?.actions[1];
  const remove = useWidgetChange<void>(
    (_, _input, perform) => perform(deleting!, "DELETE", formAddress(form!.id)),
    {
      onSaved: unsaved.release,
      onDone: () => unsaved.leave(path(pathToModule(module.key)), { replace: true }),
    },
  );

  // The records it is tried with: those of its module first.
  const [asked, setAsked] = useState<string | null>(null);
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const object =
    data.objects.find((one) => one.object === asked) ??
    data.objects.find((one) => blockOf(data.structure, one.object) === module.key) ??
    data.objects[0];
  const tried = places.filter((place) => place.key !== "");
  const plugs = plugsFor(tried, object?.information ?? [], chosen);
  const complete = tried.every((place) => !place.required || plugs[place.key]);
  // It has no name yet, or its name is being typed: its code can already be tried.
  const file = key || "form";
  const preview = useFormPreview(
    readOnly || !object || !complete || tried.length === 0
      ? null
      : {
          key: file,
          places: tried.map((place) => ({
            ...place,
            labels: place.labels[own]?.trim() ? place.labels : { ...place.labels, [own]: place.key },
          })),
          files: filesOf(file, settings),
          object: object.object,
          plugs,
        },
  );
  /** Of the code as it is now, or as it was saved last. */
  const problemIn = (error: unknown) => {
    const found = error instanceof ApiError ? fileOf(error.field) : null;
    const reason = error instanceof ApiError ? error.reason : null;
    if (found === null) return null;
    const line = reason && "line" in reason ? Number(reason.line) : null;
    return { file: found, line, text: messageOf(error) };
  };
  const wrong = problemIn(save.error) ?? problemIn(preview.error);

  const properties: Property[] = [
    ...(form ? nameProperties(tenant, readOnly) : newNameProperties(tenant, readOnly)),
    { ...READ_ONLY, key: "key", label: t.objects.key, ...(!form && { help: t.objects.keyHelp }) },
    ...(readOnly || settings.places.length >= MAX_PLACES
      ? []
      : [
          {
            key: PLACES,
            label: t.forms.addPlace,
            group: PLACES,
            type: "custom",
            render: ({ id }) => (
              <Button
                id={id}
                onClick={() => {
                  const next = Math.max(-1, ...settings.places.map((place) => place.id)) + 1;
                  const added = { id: next, key: null, labels: {}, required: false };
                  change({ places: [...settings.places, { ...added, type: "text" }] });
                }}
              >
                <Icon name="plus" size={16} /> {t.forms.addPlace}
              </Button>
            ),
          } satisfies Property,
        ]),
    ...settings.places.flatMap((place, index) =>
      placeProperties(place, index, {
        names: (prefix) =>
          (place.key === null
            ? newNameProperties(tenant, readOnly)
            : nameProperties(tenant, readOnly)
          ).map((property) => ({ ...property, key: prefix + property.key })),
        readOnly,
        remove: () =>
          change({ places: settings.places.filter((one) => one.id !== place.id) }),
      }),
    ),
    ...RIGHTS.map(
      (right): Property => ({
        key: RIGHT + right,
        label: t.forms.rightNames[right],
        group: "rights",
        type: "check",
        ...(readOnly && { disabled: true }),
      }),
    ),
    ...reached.map(
      (service): Property => ({
        key: SERVICE + fullName(service),
        label: t.services.toCall(named(service.labels)),
        group: "rights",
        type: "check",
        // How the code calls it.
        detail: `call("${fullName(service)}", { ${inputsOf(service)} })`,
        ...(readOnly && { disabled: true }),
      }),
    ),
  ];
  const values: Record<string, Value> = {
    ...nameValues(settings.labels),
    key: key || null,
    ...Object.fromEntries(RIGHTS.map((right) => [RIGHT + right, settings.rights.includes(right)])),
    ...Object.fromEntries(settings.services.map((name) => [SERVICE + name, true])),
    ...Object.fromEntries(
      settings.places.flatMap(({ labels, type, required }, index) => {
        const prefix = `${PLACES}[${index}].`;
        return [
          ...Object.entries(nameValues(labels, `${prefix}${LABELS}`)),
          [`${prefix}key`, places[index]!.key || null],
          [`${prefix}type`, type],
          [`${prefix}required`, required],
        ];
      }),
    ),
  };
  const { error } = save;
  const refused =
    error && question === null && problemIn(error) === null
      ? { [(error instanceof ApiError && error.field) || ""]: messageOf(error) }
      : {};
  const { placed: errors, others } = sorted(refused, properties);
  if (wrong) others.unshift(t.forms.toFix);

  function onChange(property: string, value: Value) {
    const labels = renamed(settings.labels, property, value);
    if (labels) return change({ labels });
    if (property.startsWith(RIGHT)) {
      const right = property.slice(RIGHT.length);
      const ticked = RIGHTS.filter((one) =>
        one === right ? value === true : settings.rights.includes(one),
      );
      return change({ rights: ticked });
    }
    if (property.startsWith(SERVICE)) {
      const name = property.slice(SERVICE.length);
      const others = settings.services.filter((one) => one !== name);
      return change({ services: value === true ? [...others, name].toSorted() : others });
    }
    const [, index, rest] = /^places\[(\d+)\]\.(.+)$/.exec(property) ?? [];
    const place = settings.places[Number(index)];
    if (!place || !rest) return;
    const names = renamed(place.labels, rest, value);
    if (names) return changePlace(place.id, { labels: names });
    if (rest === "type") return changePlace(place.id, { type: value as FormPlaceType });
    if (rest === "required") changePlace(place.id, { required: value === true });
  }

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
            subject={`${form?.id ?? "new"}${readOnly ? " locked" : ""}`}
            kind={t.forms.kind(named(module.labels))}
            title={form ? name : t.forms.create}
            lock={lock?.why}
            done={done}
            groups={[
              { key: "general", label: t.objects.general },
              ...(form ? translations(tenant) : newTranslations(tenant)),
              ...(readOnly ? [] : [{ key: PLACES, label: t.forms.places }]),
              ...settings.places.map(({ id, labels }, index) => ({
                key: `place ${id}`,
                label: named(labels) ? t.forms.place(named(labels)) : t.forms.newPlace,
                index,
              })),
              {
                key: "rights",
                label: t.forms.rights,
                help: reached.length > 0 ? `${t.forms.never} ${t.services.unseen}` : t.forms.never,
              },
            ]}
            properties={properties}
            values={values}
            errors={errors}
            onChange={onChange}
            {...(!readOnly && { onSubmit: () => !save.isPending && !wrong && send(false) })}
            footer={
              lock ? (
                lock.action
              ) : (
                <>
                  <Others texts={others} />
                  {form ? (
                    <SaveButton changed={changed} busy={save.isPending} idle={wrong !== null} />
                  ) : (
                    <Button type="submit" primary busy={save.isPending} idle={wrong !== null}>
                      {t.forms.submit}
                    </Button>
                  )}
                  {form ? (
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
          <FormFiles
            formKey={file}
            main={settings.main}
            others={settings.others}
            readOnly={readOnly}
            onChange={change}
            problem={wrong}
          />
          {!readOnly && object && (
            <FormTry
              name={name}
              places={tried}
              objects={data.objects}
              object={object}
              plugged={pluggedIn(plugs)}
              onObject={(next) => {
                setAsked(next);
                setChosen({});
              }}
              onPlug={(place, information) => setChosen({ ...chosen, [place]: information })}
              rights={settings.rights}
              services={reached.filter((one) => settings.services.includes(fullName(one)))}
              shown={preview.data ?? null}
              why={whyNot()}
            />
          )}
        </div>
      </Layout>
      {question?.type === "places" && (
        <Dialog title={t.forms.concerned} onClose={() => setQuestion(null)}>
          <Uses uses={question.widgets} />
          <p>{t.forms.concernedHelp}</p>
          <div className="row">
            <Button primary busy={save.isPending} onClick={() => send(true)}>
              {t.forms.saveAnyway}
            </Button>
            <Button onClick={() => setQuestion(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
      {question?.type === "conflict" && again && (
        <Dialog title={t.forms.changedBy(question.by)} onClose={() => setQuestion(null)}>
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
          what={named(deleting!.names)}
          error={remove.error}
          busy={remove.isPending}
          onConfirm={() => remove.mutate()}
          onClose={() => {
            setAsksDelete(false);
            remove.reset();
          }}
        >
          {t.forms.unused}
        </Deletion>
      )}
      {unsaved.dialog}
    </>
  );

  /** What keeps the preview from showing anything. */
  function whyNot(): string | null {
    if (!complete) return t.forms.toFill;
    if (wrong) return t.forms.toFix;
    return preview.error ? messageOf(preview.error) : null;
  }
}

const inputsOf = ({ definition }: Service) =>
  definition.inputs.map(({ key }) => `${key}: "…"`).join(", ");

const pluggedIn = (plugs: ReturnType<typeof plugsFor>) =>
  Object.fromEntries(
    Object.entries(plugs).flatMap(([place, [plug]]) =>
      plug?.type === "information" ? [[place, plug.key]] : [],
    ),
  );

function placeProperties(
  place: DraftPlace,
  index: number,
  {
    names,
    readOnly,
    remove,
  }: { names: (prefix: string) => Property[]; readOnly: boolean; remove: () => void },
): Property[] {
  const prefix = `${PLACES}[${index}].`;
  const all: Property[] = [
    ...names(prefix),
    { ...READ_ONLY, key: `${prefix}key`, label: t.forms.placeKey },
    {
      key: `${prefix}type`,
      label: t.forms.placeType,
      group: "",
      type: "choice",
      required: true,
      readOnly,
      choices: TYPES.map((type) => ({ value: type, label: t.forms.types[type] })),
    },
    {
      key: `${prefix}required`,
      label: t.forms.required,
      group: "",
      type: "boolean",
      required: true,
      readOnly,
    },
    ...(readOnly
      ? []
      : [
          {
            key: `${prefix}remove`,
            label: t.forms.removePlace,
            group: "",
            type: "custom",
            render: ({ id }): ReactNode => (
              <Button id={id} onClick={remove}>
                {t.forms.removePlace}
              </Button>
            ),
          } satisfies Property,
        ]),
  ];
  return all.map((property) => ({ ...property, group: `place ${place.id}` }));
}
