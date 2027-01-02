import { type FormEvent, type ReactNode, useRef, useState } from "react";
import { Navigate, useLocation, useParams } from "react-router";
import type { Field } from "../../api/types/Field.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Action } from "../../api/types/Action.ts";
import type { PresetDeed } from "../../api/types/PresetDeed.ts";
import type { PresetDetail } from "../../api/types/PresetDetail.ts";
import type { PresetField } from "../../api/types/PresetField.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { PresetInput } from "../../api/types/PresetInput.ts";
import type { PresetObject } from "../../api/types/PresetObject.ts";
import type { PresetUpdate } from "../../api/types/PresetUpdate.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { isAboutNames, NameInputs } from "../../core/NameInputs.tsx";
import { SettingsLockNote, useSettingsLock } from "../../core/SettingsLock.tsx";
import { useOrigin } from "../../core/origin.ts";
import { useTenant } from "../../core/tenant.ts";
import { culture, languageOf, t } from "../../i18n/index.ts";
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
  SavingButton,
} from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { readNumber, typedNumber } from "../schemas/numbers.ts";
import { Deletion } from "../schemas/objects/Grid.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { lastModule } from "../schemas/objects/lastModule.ts";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { useData } from "../schemas/objects/ObjectsPage.tsx";
import { type DraftObject, draftsOf, valuesOf } from "../schemas/values.ts";
import {
  type Fillable,
  linesOf,
  optionsOf,
  partsOf,
  propertiesIn,
  sourceName,
  slotOf,
  sourcesFor,
} from "./fields.ts";
import { useFillable, usePresetActions, usePresetChange, usePresets } from "./queries.ts";
import { propertyKey } from "./start.ts";
import "../guards/guards.css";
import "./presets.css";
import { useDeleting } from "../schemas/objects/scope.ts";

const PRESETS = "objets/presets";

const deedOf = (actions: Action<PresetDeed>[], key: PresetDeed) =>
  actions.find((one) => one.key === key)!;

interface Loaded {
  presets: PresetDetail[];
  actions: Action<PresetDeed>[];
  fillable: Fillable;
  /** Name in the schemas of the objects of the module beside them. */
  usual: string[];
}

const nameOf = (object: PresetObject) => capital(ownName(object.one));

/** Loads what the screen of the objects needs to show presets instead of one of them. */
function Frame({ children }: { children: (loaded: Loaded) => ReactNode }) {
  const { tenant } = useTenant();
  const { pathname } = useLocation();
  const { data, waiting } = useData();
  const presets = usePresets();
  const fillable = useFillable();
  const actions = usePresetActions();
  if (!data) return waiting;
  if (!presets.data || !fillable.data || !actions.data) {
    const error = presets.error ?? fillable.error ?? actions.error;
    if (!error) return <Loading />;
    return (
      <LoadFailure
        error={error}
        retry={() => {
          void presets.refetch();
          void actions.refetch();
          fillable.refetch();
        }}
      />
    );
  }
  // They are of no module: the one where someone was stays beside them.
  const module = lastModule(tenant.id, data);
  const usual = objectsOf(data.structure).flatMap(({ block, target }) =>
    block === module && target ? [target] : [],
  );
  const side = <ModuleSide structure={data.structure} modules={data.modules} module={module} />;
  return (
    <Layout side={side} path={pathname}>
      <div className="guards-center stack">
        {children({
          presets: presets.data,
          fillable: fillable.data,
          actions: actions.data,
          usual,
        })}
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
                    <span className="muted">{linesOf(preset, object, fillable).join(" · ") || texts.noFields}</span>
                  </span>
                  <span className="chips">
                    <span className="chip">{texts.profiles(preset.profiles.length)}</span>
                    {preset.used_by.length > 0 && (
                      <span className="chip">{texts.imports(preset.used_by.length)}</span>
                    )}
                  </span>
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
  return <Frame>{(loaded) => <Form {...loaded} />}</Frame>;
}

export function EditPreset() {
  const { id } = useParams();
  const { path } = useTenant();
  usePageTitle(t.presets.title);
  return (
    <Frame>
      {({ presets, fillable, actions }) => {
        const preset = presets.find((one) => one.id === id);
        // Someone may have deleted it. Its object may come from a module that is gone.
        if (!preset || !fillable.objects.some(({ target }) => target === preset.target)) {
          return <Navigate to={path(PRESETS)} replace />;
        }
        return <Form key={preset.id} fillable={fillable} actions={actions} preset={preset} />;
      }}
    </Frame>
  );
}

interface Draft {
  labels: Labels;
  target: string;
  /** What it fills, in the order shown: `country`, `extended.headcount`. */
  filled: string[];
  /** Where those that are copied come from. The others are constants. */
  sources: Record<string, string>;
  fields: Record<string, string>;
  extended: DraftObject;
}

/** As it is typed: text, whatever the field. */
const typedText = (value: JsonValue) =>
  typeof value === "number" ? typedNumber(value) : String(value);

/** As the server wants it. */
function valueFor({ kind }: PresetField, text: string): JsonValue {
  if (!text.trim()) return null;
  if (kind === "boolean") return text === "true";
  return kind === "number" ? (readNumber(text) ?? text) : text;
}

/** A name and an object to make it, then the fields to fill on its own page. */
function Form({
  fillable,
  actions,
  usual = [],
  preset,
}: {
  fillable: Fillable;
  actions: Action<PresetDeed>[];
  usual?: string[];
  preset?: PresetDetail;
}) {
  const texts = t.presets;
  const { tenant, perform, path } = useTenant();
  const action = deedOf(actions, preset ? "change" : "add");
  const locked = usePresetLock();
  const { objects, schemas } = fillable;
  const origin = useOrigin();
  const [draft, setDraft] = useState<Draft>(() => {
    const target =
      preset?.target ?? (objects.find((one) => usual.includes(one.target)) ?? objects[0]!).target;
    const { fields = {}, extended = {} } = preset ?? {};
    const [own, added] = [partsOf(fields), partsOf(extended)];
    const columns = objects.find((one) => one.target === target)!.fields;
    const properties = propertiesIn(target, fillable).filter(({ key }) => key in extended);
    return {
      labels: preset?.labels ?? {},
      target,
      filled: [
        ...columns.map(({ key }) => key).filter((key) => key in fields),
        ...properties.map(({ key }) => propertyKey(key)),
      ],
      sources: {
        ...own.sources,
        ...Object.fromEntries(
          Object.entries(added.sources).map(([key, source]) => [propertyKey(key), source]),
        ),
      },
      fields: Object.fromEntries(
        Object.entries(own.constants).map(([key, value]) => [key, typedText(value!)]),
      ),
      extended: draftsOf(properties, added.constants, schemas),
    };
  });
  const [before] = useState(draft);
  const [deleting, setDeleting] = useDeleting();
  const object = objects.find(({ target }) => target === draft.target)!;
  const properties = propertiesIn(draft.target, fillable);
  const form = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(JSON.stringify(draft) !== JSON.stringify(before), form);
  const back = () => unsaved.leave(path(PRESETS), { replace: true });
  const has = (key: string) => draft.filled.includes(key);
  const save = usePresetChange(
    () => {
      if (!preset) {
        const input: PresetInput = {
          labels: draft.labels,
          target: draft.target,
          fields: {},
          extended: {},
        };
        return perform<PresetDetail>(action, "POST", "/presets", input);
      }
      const fill = (key: string, value: JsonValue): PresetFill => {
        const source = draft.sources[key];
        return source ? { mode: "copy", source } : { mode: "constant", value };
      };
      const columns = object.fields.filter(({ key }) => has(key));
      const added = properties.filter(({ key }) => has(propertyKey(key)));
      const typed = valuesOf(added, draft.extended, schemas);
      const update: PresetUpdate = {
        labels: draft.labels,
        fields: Object.fromEntries(
          columns.map((field) => [
            field.key,
            fill(field.key, valueFor(field, draft.fields[field.key] ?? "")),
          ]),
        ),
        // The server tells which ones have no value.
        extended: Object.fromEntries(
          added.map(({ key }) => [key, fill(propertyKey(key), typed[key] ?? null)]),
        ),
      };
      return perform<PresetDetail>(action, "PUT", `/presets/${preset.id}`, update);
    },
    {
      onSaved: unsaved.release,
      // Once made, on to its fields.
      onDone: ({ id }) =>
        preset ? back() : unsaved.leave(path(`${PRESETS}/${id}`), { replace: true }),
    },
  );
  useFocusOnRefusal(save.error, form);
  const { error } = save;
  const shownBelow =
    isAboutNames(error, tenant) || draft.filled.some((key) => problemOf(error, pathOf(key)));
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
            help={preset ? texts.objectFixed : texts.objectHelp}
            disabled={Boolean(preset)}
            value={draft.target}
            onChange={(target) => setDraft({ ...draft, target })}
            options={objects.map((one) => ({ value: one.target, label: nameOf(one) }))}
          />
          {preset && (
            <Fields
              draft={draft}
              onChange={(change) => {
                setDraft({ ...draft, ...change });
                // What was wrong may no longer be there.
                if (error) save.reset();
              }}
              object={object}
              properties={properties}
              fillable={fillable}
              locked={locked}
              error={error}
            />
          )}
          {!shownBelow && <ErrorNote error={error} />}
          <div className="row apart">
            <div className="row">
              {preset ? (
                <SavingButton locked={locked} busy={save.isPending}>
                  {t.common.save}
                </SavingButton>
              ) : (
                <Button type="submit" primary writes locked={locked} busy={save.isPending}>
                  {ownName(action.names)}
                </Button>
              )}
              <LinkButton to={path((!preset && origin) || PRESETS)}>{t.common.cancel}</LinkButton>
            </div>
            {preset && (
              <Button danger writes locked={locked} onClick={() => setDeleting(true)}>
                {t.common.delete}
              </Button>
            )}
          </div>
        </form>
        {deleting && preset && (
          <Delete
            preset={preset}
            action={deedOf(actions, "delete")}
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

/** In the words of the server. */
const pathOf = (key: string) => (key.startsWith("extended.") ? key : `fields.${key}`);

/** Those that it fills, each with the way to, and the others to add. */
function Fields({
  draft,
  onChange,
  object,
  properties,
  fillable,
  locked,
  error,
}: {
  draft: Draft;
  onChange: (change: Partial<Draft>) => void;
  object: PresetObject;
  properties: Field[];
  fillable: Fillable;
  locked: boolean;
  error: unknown;
}) {
  const texts = t.presets;
  const { filled, sources, fields, extended } = draft;
  const all = [
    // What only a service finds is not chosen here.
    ...object.fields.filter(({ found }) => !found).map((column) => ({
      key: column.key,
      name: ownName(column.names),
      from: sourcesFor(
        object,
        { kind: column.kind, list: column.list, multiple: false },
        sources[column.key],
      ),
      copied: false,
      value: <ColumnValue {...{ column, fields, fillable, error, onChange }} />,
    })),
    ...properties.flatMap((property) => {
      const key = propertyKey(property.key);
      const slot = slotOf(property);
      const from = slot ? sourcesFor(object, slot, sources[key]) : [];
      // Nobody is set once and for all: they are not in every environment.
      const copied = property.type === "link";
      if (copied && from.length === 0) return [];
      return {
        key,
        name: named(property.labels),
        from,
        copied,
        value: (
          <ExtendedInput
            // Its name is above.
            fields={[
              { ...property, labels: { [languageOf(culture)]: texts.value }, required: true },
            ]}
            drafts={extended}
            onChange={(extended) => onChange({ extended })}
            schemas={fillable.schemas}
            error={error}
            path="extended"
          />
        ),
      };
    }),
  ];
  const left = all.filter(({ key }) => !filled.includes(key));
  return (
    <fieldset disabled={locked} className="stack tight">
      <legend>
        <strong>{texts.fields}</strong>
      </legend>
      <p className="muted">{texts.fieldsHelp}</p>
      {filled.length === 0 && <p>{texts.noFields}</p>}
      {filled.map((key) => {
        const field = all.find((one) => one.key === key);
        if (!field) return null;
        const { [key]: source, ...others } = sources;
        const modes: ("constant" | "copy")[] = field.copied
          ? ["copy"]
          : field.from.length
            ? ["constant", "copy"]
            : ["constant"];
        return (
          <fieldset key={key} className="preset-field" aria-label={field.name}>
            <div className="row apart">
              <strong>{field.name}</strong>
              <Button
                aria-label={t.common.removeThis(field.name)}
                onClick={() => onChange({ filled: filled.filter((one) => one !== key) })}
              >
                {t.common.remove}
              </Button>
            </div>
            <div className="preset-fill">
              <Select
                label={texts.mode}
                value={source ? "copy" : "constant"}
                onChange={(mode) =>
                  onChange({
                    sources: mode === "copy" ? { ...sources, [key]: field.from[0]!.key } : others,
                  })
                }
                options={modes.map((mode) => ({ value: mode, label: texts.modes[mode] }))}
              />
              {source ? (
                <Select
                  label={texts.source}
                  value={source}
                  onChange={(source) =>
                    onChange({ sources: { ...sources, [key]: source } })
                  }
                  options={field.from.map((one) => ({ value: one.key, label: sourceName(one) }))}
                  error={problemOf(error, pathOf(key))}
                />
              ) : (
                field.value
              )}
            </div>
          </fieldset>
        );
      })}
      {left.length > 0 && (
        <Select
          label={texts.addField}
          value=""
          onChange={(key) => {
            const added = all.find((one) => one.key === key);
            if (!added) return;
            onChange({
              filled: [...filled, key],
              ...(added.copied && { sources: { ...sources, [key]: added.from[0]!.key } }),
            });
          }}
          options={[
            { value: "", label: t.objects.choose },
            ...left.map(({ key, name }) => ({ value: key, label: name })),
          ]}
        />
      )}
    </fieldset>
  );
}

function ColumnValue({
  column,
  fields,
  fillable,
  error,
  onChange,
}: {
  column: PresetField;
  fields: Draft["fields"];
  fillable: Fillable;
  error: unknown;
  onChange: (change: Partial<Draft>) => void;
}) {
  const value = fields[column.key] ?? "";
  const common = {
    label: t.presets.value,
    value,
    onChange: (value: string) => onChange({ fields: { ...fields, [column.key]: value } }),
    error: problemOf(error, `fields.${column.key}`),
  };
  const options = optionsOf(column, value, fillable);
  if (options) return <Select {...common} options={options} />;
  return (
    <TextInput
      {...common}
      autoComplete="off"
      {...(column.kind === "date" && { type: "date", max: "9999-12-31" })}
      {...(column.kind === "number" && { inputMode: "decimal" })}
    />
  );
}

function Delete({
  preset,
  action,
  onClose,
  onDeleted,
  onDone,
}: {
  preset: PresetDetail;
  action: Action<PresetDeed>;
  onClose: () => void;
  onDeleted: () => void;
  onDone: () => void;
}) {
  const { perform } = useTenant();
  const remove = usePresetChange(() => perform<void>(action, "DELETE", `/presets/${preset.id}`), {
    onSaved: onDeleted,
    onDone,
  });
  return (
    <Deletion
      name={named(preset.labels)}
      what={ownName(action.names)}
      error={remove.error}
      busy={remove.isPending}
      onConfirm={() => remove.mutate()}
      onClose={onClose}
    >
      {t.presets.deletion(preset.profiles.length)}{" "}
      {preset.used_by.length > 0 &&
        t.presets.deletionFor(preset.used_by.map(({ labels }) => named(labels)))}
    </Deletion>
  );
}
