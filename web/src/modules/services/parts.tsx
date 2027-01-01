/** What makes an OpenAPI service: what its method expects, its scripts, and what it is given. */
import type { Dispatch, ReactNode, SetStateAction } from "react";
import { ApiError } from "../../api/error.ts";
import type { ExternalMethodView } from "../../api/types/ExternalMethodView.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { ServiceInputType } from "../../api/types/ServiceInputType.ts";
import type { ServiceTrouble } from "../../api/types/ServiceTrouble.ts";
import { languagesOf } from "../../core/languages.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { capital, languageName } from "../../i18n/words.ts";
import { Code } from "../../ui/code/index.tsx";
import { Button, Checkbox, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { useProposedName } from "../schemas/objects/proposals.ts";
import { useNorms } from "../schemas/queries.ts";
import { proposalsFor, type Readable } from "../transactions/proposals.ts";
import { Asked } from "./contracts/Exchange.tsx";
import {
  type DraftInput,
  fieldsIn,
  INPUT_TYPES,
  isWritten,
  keysOf,
  MAX_INPUTS,
  NEW_INPUT,
  nextId,
  type Script,
  type ServiceSettings,
} from "./draft.ts";

export interface PartProps {
  settings: ServiceSettings;
  change: (more: Partial<ServiceSettings>) => void;
  readOnly: boolean;
  /** Of the last save. */
  error: unknown;
}

const problemIn = (error: unknown, field: string) =>
  error instanceof ApiError && error.field === field ? messageOf(error) : null;

/** What a script gave as it runs, or why it does not. */
export function TroubleNote({ trouble }: { trouble: ServiceTrouble }) {
  return (
    <>
      <p className="banner alert">{textOf(trouble.failure) ?? t.failures.invalid}</p>
      <Detail text={trouble.detail} />
    </>
  );
}

/** In French whatever the language: these are the words of the engine. */
const Detail = ({ text }: { text: string | null }) =>
  text && (
    <p className="muted service-detail" lang="fr">
      {text}
    </p>
  );

/** One of the scripts, with what is wrong in it. */
export function ScriptEditor({
  script,
  label,
  settings,
  change,
  readOnly,
  error,
  trouble,
  readable,
  given,
}: PartProps & {
  script: Script;
  label: string;
  /** What came of running it. */
  trouble: ServiceTrouble | null;
  /** What it can read, and what it has to give. */
  readable: Readable[];
  given: Readable[];
}) {
  const refused = problemIn(error, `definition.${script}`);
  const reason = refused && error instanceof ApiError ? error.reason : null;
  const wrong = reason?.reason === "service_script_wrong" ? reason : null;
  const ran = trouble?.failure.reason === "service_script" && trouble.failure.script === script ? trouble : null;
  const failure = ran?.failure.reason === "service_script" ? ran.failure : null;
  const at = wrong ?? failure;
  const text = refused ?? (failure && textOf(failure));
  return (
    <div className="stack tight service-script">
      <h3>{label}</h3>
      <Code
        label={label}
        value={settings[script]}
        onChange={readOnly ? undefined : (value) => change({ [script]: value })}
        problem={at && at.line !== null && text ? { line: at.line, column: at.column, text } : null}
        proposals={(code, place) =>
          proposalsFor(code, place, readable, given.map(({ name, about }) => ({ name, about })))
        }
      />
      {text && (
        <p role="alert" className="error">
          {text}
        </p>
      )}
      <Detail text={wrong?.detail ?? ran?.detail ?? null} />
    </div>
  );
}

/** What the method expects, beside the scripts that give it. */
export function Expected({
  view,
  object,
  ...parts
}: PartProps & {
  view: ExternalMethodView;
  /** What the record has. `null` without any. */
  object: { name: string; fields: Readable[] } | null;
  trouble: ServiceTrouble | null;
}) {
  const texts = t.services;
  const { parameters, body } = view.method;
  const { inputs } = parts.settings;
  const keys = keysOf(inputs);
  const readable: Readable[] = [
    ...(object?.fields ?? []),
    ...inputs.flatMap(({ labels }, index) =>
      keys[index] ? [{ name: keys[index], about: named(labels) }] : [],
    ),
  ];
  const written = isWritten(body);
  return (
    <section className="card stack tight" aria-label={texts.expected}>
      <h2>{texts.expected}</h2>
      <div className="service-sides">
        <div className="stack tight">
          <Asked view={view} />
        </div>
        {(parameters.length > 0 || written) && (
          <div className="stack">
            {parameters.length > 0 && (
              <ScriptEditor
                {...parts}
                script="parameters"
                label={texts.parametersScript}
                readable={readable}
                given={parameters.map(({ name, documentation }) => ({ name, about: documentation ?? undefined }))}
              />
            )}
            {written && (
              <ScriptEditor
                {...parts}
                script="body"
                label={parameters.length > 0 ? texts.bodyScript : texts.script}
                readable={readable}
                given={fieldsIn(view.models, body?.shape)}
              />
            )}
            <p className="muted">
              {object ? texts.scriptHelp(object.name) : texts.scriptAlone}{" "}
              {!parts.readOnly && texts.writeHelp}
            </p>
          </div>
        )}
      </div>
    </section>
  );
}

/** Its names, in the languages of the company. The one in English makes its key, once. */
function Names({
  input: { key, labels },
  field,
  onChange,
  readOnly,
  error,
}: Pick<PartProps, "readOnly" | "error"> & {
  input: DraftInput;
  field: string;
  onChange: (labels: Labels) => void;
}) {
  const { tenant } = useTenant();
  const [own, ...others] = languagesOf(tenant);
  const languages = [own, ...(key === null && own !== "en" ? (["en"] as const) : [])];
  const all = [...languages, ...others.filter((one) => !languages.includes(one))];
  const proposed = useProposedName(
    { from: own, to: "en", name: labels[own] ?? "", other: labels.en ?? "" },
    key === null && !readOnly,
    (en) => onChange({ ...labels, en }),
  );
  return all.map((language) => (
    <TextInput
      key={language}
      label={
        language === own
          ? t.common.name
          : language === "en" && key === null
            ? t.objects.englishName
            : capital(languageName(language))
      }
      value={labels[language] ?? ""}
      onChange={(name) => onChange({ ...labels, [language]: name })}
      readOnly={readOnly}
      {...(language === "en" && proposed && { help: t.objects.proposed })}
      error={
        problemIn(error, `${field}.labels.${language}`) ??
        (language === (key === null ? "en" : own) ? problemIn(error, `${field}.key`) : null)
      }
    />
  ));
}

/** Among the norms of a text. */
const NO_NORM = "";

export function Given({ settings, change, readOnly, error }: PartProps) {
  const { inputs } = settings;
  const texts = t.services;
  const norms = useNorms().data ?? [];
  const keys = keysOf(inputs);
  const set = (id: number, more: Partial<DraftInput>) =>
    change({ inputs: inputs.map((one) => (one.id === id ? { ...one, ...more } : one)) });
  const problem = problemIn(error, "definition.inputs");
  return (
    <section className="card stack tight" aria-label={texts.given}>
      <div>
        <h2>{texts.given}</h2>
        <p className="muted">{texts.givenHelp}</p>
      </div>
      {inputs.map((input, index) => (
        <div key={input.id} className="service-line service-input">
          <Names
            input={input}
            field={`definition.inputs[${index}]`}
            onChange={(labels) => set(input.id, { labels })}
            readOnly={readOnly}
            error={error}
          />
          <Select
            label={texts.type}
            value={input.type}
            onChange={(value) => {
              const type = value as ServiceInputType;
              set(input.id, { type, ...(type !== "text" && { norm: null }) });
            }}
            options={INPUT_TYPES.map((value) => ({ value, label: t.schemas.types[value] }))}
            disabled={readOnly}
          />
          {input.type === "text" && (
            <Select
              label={t.norms.norm}
              value={input.norm ?? NO_NORM}
              onChange={(value) => set(input.id, { norm: value === NO_NORM ? null : value })}
              options={[
                { value: NO_NORM, label: t.norms.none },
                ...norms.map(({ key, labels }) => ({ value: key, label: named(labels) })),
              ]}
              disabled={readOnly}
              error={problemIn(error, `definition.inputs[${index}].norm`)}
            />
          )}
          <div className="service-end">
            <Checkbox
              label={t.common.required}
              checked={input.required}
              disabled={readOnly}
              onChange={(required) => set(input.id, { required })}
            />
            {!readOnly && (
              <Button
                aria-label={texts.remove(named(input.labels))}
                onClick={() => change({ inputs: inputs.filter(({ id }) => id !== input.id) })}
              >
                {texts.removeOne}
              </Button>
            )}
          </div>
          {keys[index] && (
            <p className="muted service-key">
              {texts.readAs} <code>$.{keys[index]}</code>
            </p>
          )}
        </div>
      ))}
      {problem && (
        <p role="alert" className="error">
          {problem}
        </p>
      )}
      {!readOnly && inputs.length < MAX_INPUTS && (
        <div>
          <Button onClick={() => change({ inputs: [...inputs, { ...NEW_INPUT, id: nextId(inputs) }] })}>
            <Icon name="plus" size={16} /> {texts.addInput}
          </Button>
        </div>
      )}
    </section>
  );
}

/** What is typed for one of the inputs, to try the service. */
export type Typed = Record<number, string>;

export function TypedInput({
  input: { id, labels, type, required },
  typed,
  onType,
  error,
}: {
  input: DraftInput;
  typed: Typed;
  onType: Dispatch<SetStateAction<Typed>>;
  error: string | null;
}): ReactNode {
  const common = {
    label: named(labels) || t.services.unnamed,
    optional: !required,
    value: typed[id] ?? "",
    onChange: (value: string) => onType((now) => ({ ...now, [id]: value })),
    error,
  };
  if (type === "boolean") {
    const options = [
      { value: "", label: t.common.notFilled },
      { value: "true", label: t.common.yes },
      { value: "false", label: t.common.no },
    ];
    return <Select {...common} options={options} />;
  }
  if (type === "date") return <TextInput {...common} type="date" max="9999-12-31" />;
  return <TextInput {...common} {...(type === "number" && { inputMode: "decimal" })} />;
}
