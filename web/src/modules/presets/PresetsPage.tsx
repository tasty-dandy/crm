import { type FormEvent, type ReactNode, useState } from "react";
import { Navigate, useLocation, useParams } from "react-router";
import type { Labels } from "../../api/types/Labels.ts";
import type { PresetDetail } from "../../api/types/PresetDetail.ts";
import type { PresetField } from "../../api/types/PresetField.ts";
import type { PresetInput } from "../../api/types/PresetInput.ts";
import type { PresetObject } from "../../api/types/PresetObject.ts";
import type { PresetUpdate } from "../../api/types/PresetUpdate.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { isAboutNames, NameInputs } from "../../core/NameInputs.tsx";
import { SettingsLockNote, useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import {
  BackLink,
  Button,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  Opener,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { readNumber, typedNumber } from "../schemas/numbers.ts";
import { Deletion } from "../schemas/objects/Grid.tsx";
import { Layout, objectsOf } from "../schemas/objects/Layout.tsx";
import { scopeOf } from "../schemas/objects/model.ts";
import { Choices, useData } from "../schemas/objects/ObjectsPage.tsx";
import { type DraftObject, draftsOf, valuesOf } from "../schemas/values.ts";
import { type Fillable, linesOf, optionsOf, propertiesIn } from "./fields.ts";
import { useFillable, usePresetChange, usePresets } from "./queries.ts";
import "../guards/guards.css";

const PRESETS = "objets/presets";

interface Loaded {
  presets: PresetDetail[];
  fillable: Fillable;
}

const nameOf = (object: PresetObject) => capital(ownName(object.one));

/** Loads what the screen of the objects needs to show presets instead of one of them. */
function Frame({ children }: { children: (loaded: Loaded) => ReactNode }) {
  const { can } = useTenant();
  const { pathname } = useLocation();
  const { data, waiting } = useData();
  const presets = usePresets();
  const fillable = useFillable();
  if (!data) return waiting;
  if (!presets.data || !fillable.data) {
    const error = presets.error ?? fillable.error;
    if (!error) return <Loading />;
    return (
      <LoadFailure
        error={error}
        retry={() => {
          void presets.refetch();
          fillable.refetch();
        }}
      />
    );
  }
  const first = objectsOf(data.structure)[0]!.object;
  const scope = scopeOf(data.structure, data.schemas, data.lists, first, can)!;
  const side = <Choices scope={scope} modules={data.modules} norms={data.norms} place={null} />;
  return (
    <Layout side={side} path={pathname}>
      <div className="guards-center stack">
        {children({ presets: presets.data, fillable: fillable.data })}
      </div>
    </Layout>
  );
}

function Lock() {
  const { tenant, can } = useTenant();
  return can("presets.write") ? (
    <SettingsLockNote />
  ) : (
    <LockNote title={t.common.readOnly}>
      {t.common.askAccess(t.presets.toEdit, tenant.name)}
    </LockNote>
  );
}

function usePresetLock() {
  const { can } = useTenant();
  const locked = useSettingsLock();
  return locked || !can("presets.write");
}

/** Those of the company, by object. */
export function PresetList() {
  usePageTitle(t.presets.title);
  return <Frame>{(loaded) => <List {...loaded} />}</Frame>;
}

function List({ presets, fillable }: Loaded) {
  const texts = t.presets;
  const { path } = useTenant();
  const locked = usePresetLock();
  const create = (
    <LinkButton primary writes locked={locked} to={path(`${PRESETS}/nouveau`)}>
      <Icon name="plus" /> {texts.create}
    </LinkButton>
  );
  return (
    <>
      <Lock />
      <div className="row apart">
        <h2>{texts.title}</h2>
        {presets.length > 0 && create}
      </div>
      {presets.length === 0 ? (
        <div className="card centered">
          <h3>{texts.none}</h3>
          <p className="muted">{texts.intro}</p>
          {create}
        </div>
      ) : (
        <p className="muted">{texts.intro}</p>
      )}
      {fillable.objects.map((object) => {
        const ours = presets
          .filter(({ target }) => target === object.target)
          .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
        if (ours.length === 0) return null;
        return (
          <section key={object.target} className="stack tight" aria-label={nameOf(object)}>
            <h3>{nameOf(object)}</h3>
            <ul className="stack tight">
              {ours.map((preset) => (
                <li key={preset.id} className="card row apart opens">
                  <span className="lines grow">
                    <strong>
                      <Opener to={path(`${PRESETS}/${preset.id}`)}>{named(preset.labels)}</Opener>
                    </strong>
                    <span className="muted">{linesOf(preset, object, fillable).join(" · ")}</span>
                  </span>
                  <span className="chip">{texts.profiles(preset.profiles.length)}</span>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </>
  );
}

export function NewPreset() {
  const { path } = useTenant();
  const locked = usePresetLock();
  usePageTitle(t.presets.create);
  if (locked) return <Navigate to={path(PRESETS)} replace />;
  return <Frame>{({ fillable }) => <Form fillable={fillable} />}</Frame>;
}

export function EditPreset() {
  const { id } = useParams();
  const { path } = useTenant();
  usePageTitle(t.presets.title);
  return (
    <Frame>
      {({ presets, fillable }) => {
        const preset = presets.find((one) => one.id === id);
        // Someone may have deleted it. Its object may come from a module that is gone.
        if (!preset || !fillable.objects.some(({ target }) => target === preset.target)) {
          return <Navigate to={path(PRESETS)} replace />;
        }
        return <Form key={preset.id} fillable={fillable} preset={preset} />;
      }}
    </Frame>
  );
}

interface Draft {
  labels: Labels;
  target: string;
  fields: Record<string, string>;
  extended: DraftObject;
}

/** As it is typed: text, whatever the field. */
const typedText = (value: JsonValue) =>
  typeof value === "number" ? typedNumber(value) : String(value);

/** As the server wants it. */
function valueFor({ kind }: PresetField, text: string): JsonValue {
  if (kind === "boolean") return text === "true";
  return kind === "number" ? (readNumber(text) ?? text) : text;
}

function Form({ fillable, preset }: { fillable: Fillable; preset?: PresetDetail }) {
  const texts = t.presets;
  const { tenant, api, path } = useTenant();
  const locked = usePresetLock();
  const { objects, schemas } = fillable;
  const [draft, setDraft] = useState<Draft>(() => {
    const target = preset?.target ?? objects[0]!.target;
    const fields = Object.entries(preset?.fields ?? {});
    return {
      labels: preset?.labels ?? {},
      target,
      fields: Object.fromEntries(fields.map(([key, value]) => [key, typedText(value!)])),
      extended: draftsOf(propertiesIn(target, fillable), preset?.extended ?? {}, schemas),
    };
  });
  const [before] = useState(draft);
  const [deleting, setDeleting] = useState(false);
  const object = objects.find(({ target }) => target === draft.target)!;
  const properties = propertiesIn(draft.target, fillable);
  const unsaved = useUnsavedChanges(JSON.stringify(draft) !== JSON.stringify(before));
  const back = () => unsaved.leave(path(PRESETS), { replace: true });
  const save = usePresetChange(
    () => {
      const filled = object.fields.filter(({ key }) => draft.fields[key]?.trim());
      const update: PresetUpdate = {
        labels: draft.labels,
        fields: Object.fromEntries(
          filled.map((field) => [field.key, valueFor(field, draft.fields[field.key]!)]),
        ),
        extended: valuesOf(properties, draft.extended, schemas),
      };
      const input: PresetInput = { ...update, target: draft.target };
      return preset
        ? api<PresetDetail>("PUT", `/presets/${preset.id}`, update)
        : api<PresetDetail>("POST", "/presets", input);
    },
    { onSaved: unsaved.release, onDone: back },
  );
  const form = useFocusOnRefusal(save.error);
  const { error } = save;
  const shownBelow =
    isAboutNames(error, tenant) ||
    object.fields.some(({ key }) => problemOf(error, `fields.${key}`)) ||
    properties.some(({ key }) => problemOf(error, `extended.${key}`));
  const setField = (key: string) => (value: string) =>
    setDraft({ ...draft, fields: { ...draft.fields, [key]: value } });
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!locked && !save.isPending) save.mutate();
  };
  return (
    <>
      <BackLink to={path(PRESETS)}>{texts.title}</BackLink>
      <Lock />
      <section className="card stack edit">
        <h2>{preset ? named(preset.labels) : texts.create}</h2>
        <form ref={form} noValidate className="stack" onSubmit={submit}>
          <NameInputs
            label={texts.name}
            placeholder={texts.example}
            readOnly={locked}
            value={draft.labels}
            onChange={(labels) => setDraft({ ...draft, labels })}
            error={error}
          />
          <Select
            label={texts.object}
            help={preset ? texts.objectFixed : undefined}
            disabled={Boolean(preset)}
            value={draft.target}
            onChange={(target) =>
              setDraft({
                ...draft,
                target,
                fields: {},
                extended: draftsOf(propertiesIn(target, fillable), {}, schemas),
              })
            }
            options={objects.map((one) => ({ value: one.target, label: nameOf(one) }))}
          />
          <fieldset disabled={locked} className="stack tight">
            <legend>
              <strong>{texts.values}</strong>
            </legend>
            <p className="muted">{texts.valuesHelp}</p>
            {object.fields.map((field) => {
              const value = draft.fields[field.key] ?? "";
              const common = {
                label: ownName(field.names),
                value,
                onChange: setField(field.key),
                error: problemOf(error, `fields.${field.key}`),
              };
              const options = optionsOf(field, value, fillable);
              if (options) return <Select key={field.key} {...common} options={options} />;
              return (
                <TextInput
                  key={field.key}
                  {...common}
                  autoComplete="off"
                  {...(field.kind === "date" && { type: "date", max: "9999-12-31" })}
                  {...(field.kind === "number" && { inputMode: "decimal" })}
                />
              );
            })}
            <ExtendedInput
              fields={properties}
              drafts={draft.extended}
              onChange={(extended) => setDraft({ ...draft, extended })}
              schemas={schemas}
              error={error}
              path="extended"
            />
          </fieldset>
          {!shownBelow && <ErrorNote error={error} />}
          <div className="row apart">
            <div className="row">
              <Button type="submit" primary writes locked={locked} busy={save.isPending}>
                {preset ? t.common.save : texts.submit}
              </Button>
              <LinkButton to={path(PRESETS)}>{t.common.cancel}</LinkButton>
            </div>
            {preset && (
              <Button writes locked={locked} onClick={() => setDeleting(true)}>
                {t.common.delete}
              </Button>
            )}
          </div>
        </form>
        {deleting && preset && (
          <Delete
            preset={preset}
            onClose={() => setDeleting(false)}
            onDeleted={unsaved.release}
            onDone={back}
          />
        )}
        {unsaved.dialog}
      </section>
    </>
  );
}

function Delete({
  preset,
  onClose,
  onDeleted,
  onDone,
}: {
  preset: PresetDetail;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const { api } = useTenant();
  const remove = usePresetChange(() => api<void>("DELETE", `/presets/${preset.id}`), {
    onSaved: onDeleted,
    onDone,
  });
  return (
    <Deletion
      name={named(preset.labels)}
      what={t.presets.delete}
      error={remove.error}
      busy={remove.isPending}
      onConfirm={() => remove.mutate()}
      onClose={onClose}
    >
      {t.presets.deletion(preset.profiles.length)}
    </Deletion>
  );
}
