/** The three steps of a service: what it is given, what the CRM sends, what is kept. */
import type { Labels } from "../../api/types/Labels.ts";
import type { SentPlace } from "../../api/types/SentPlace.ts";
import type { ServiceBody } from "../../api/types/ServiceBody.ts";
import type { ServiceInputType } from "../../api/types/ServiceInputType.ts";
import type { ServiceMethod } from "../../api/types/ServiceMethod.ts";
import type { ServiceReceived } from "../../api/types/ServiceReceived.ts";
import type { ServiceTrial } from "../../api/types/ServiceTrial.ts";
import { languagesOf } from "../../core/languages.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { capital, languageName } from "../../i18n/words.ts";
import { Button, Checkbox, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { useProposedName } from "../schemas/objects/proposals.ts";
import { useNorms } from "../schemas/queries.ts";
import {
  type DraftInput,
  type DraftOutput,
  type DraftPart,
  type DraftSent,
  hasBody,
  INPUT_TYPES,
  keysOf,
  MAX,
  METHODS,
  NEW_INPUT,
  nextId,
  offered,
  pathOf,
  type ServiceSettings,
  written,
} from "./draft.ts";

export interface PartProps {
  settings: ServiceSettings;
  change: (more: Partial<ServiceSettings>) => void;
  readOnly: boolean;
  /** What is wrong with a value, in the words of the server. */
  problem: (field: string) => string | null;
}

/** Its names, in the languages of the company. The one in English makes its key, once. */
function Names({
  part: { key, labels },
  field,
  onChange,
  readOnly,
  problem,
}: Pick<PartProps, "readOnly" | "problem"> & {
  part: DraftPart;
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
        problem(`${field}.labels.${language}`) ??
        (language === (key === null ? "en" : own) ? problem(`${field}.key`) : null)
      }
    />
  ));
}

function RemoveButton({ name, onClick }: { name: string; onClick: () => void }) {
  return (
    <Button aria-label={t.services.remove(name)} onClick={onClick}>
      {t.services.removeOne}
    </Button>
  );
}

function AddButton({ children, onClick }: { children: string; onClick: () => void }) {
  return (
    <div>
      <Button onClick={onClick}>
        <Icon name="plus" size={16} /> {children}
      </Button>
    </div>
  );
}

const replaced = <Part extends { id: number }>(parts: Part[], id: number, more: Partial<Part>) =>
  parts.map((part) => (part.id === id ? { ...part, ...more } : part));

const Problem = ({ text }: { text: string | null }) =>
  text && (
    <p role="alert" className="error">
      {text}
    </p>
  );

/** Among the norms of a text. */
const NO_NORM = "";

export function Given({ settings, change, readOnly, problem }: PartProps) {
  const { inputs, sent } = settings;
  const texts = t.services;
  const norms = useNorms().data ?? [];
  const set = (id: number, more: Partial<DraftInput>) =>
    change({ inputs: replaced(inputs, id, more) });
  return (
    <section className="card stack tight" aria-label={texts.given}>
      <div>
        <h2>{texts.given}</h2>
        <p className="muted">{texts.givenHelp}</p>
      </div>
      {inputs.map((input, index) => (
        <div key={input.id} className="service-line service-input">
          <Names
            part={input}
            field={`definition.inputs[${index}]`}
            onChange={(labels) => set(input.id, { labels })}
            readOnly={readOnly}
            problem={problem}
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
              error={problem(`definition.inputs[${index}].norm`)}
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
              <RemoveButton
                name={named(input.labels)}
                onClick={() =>
                  change({
                    inputs: inputs.filter(({ id }) => id !== input.id),
                    // What was sent of it has nothing left to send.
                    sent: sent.filter((one) => one.input !== input.id),
                  })
                }
              />
            )}
          </div>
        </div>
      ))}
      <Problem text={problem("definition.inputs")} />
      {!readOnly && inputs.length < MAX.inputs && (
        <AddButton
          onClick={() => change({ inputs: [...inputs, { ...NEW_INPUT, id: nextId(inputs) }] })}
        >
          {texts.addInput}
        </AddButton>
      )}
    </section>
  );
}

const PLACES: SentPlace[] = ["query", "path", "header", "body"];
/** Among what a value can be: always the same. */
const SAME = "";

export function SentCard({ settings, change, readOnly, problem }: PartProps) {
  const { inputs, sent, method, address, body } = settings;
  const texts = t.services;
  const names = keysOf(inputs);
  const nameOf = (id: number) => {
    const index = inputs.findIndex((input) => input.id === id);
    return named(inputs[index]?.labels ?? {}) || names[index] || texts.unnamed;
  };
  const line = (one: DraftSent, index: number) => {
    const field = `definition.sent[${index}]`;
    const set = (more: Partial<DraftSent>) => change({ sent: replaced(sent, one.id, more) });
    return (
      <div key={one.id} className="service-line">
        <Select
          label={texts.place}
          value={one.place}
          onChange={(place) => set({ place: place as SentPlace })}
          options={PLACES.filter((place) => place !== "body" || hasBody(method) || one.place === place).map(
            (value) => ({ value, label: texts.places[value] }),
          )}
          disabled={readOnly}
          error={problem(`${field}.place`)}
        />
        <TextInput
          label={texts.sentName}
          value={one.name}
          onChange={(name) => set({ name })}
          readOnly={readOnly}
          error={problem(`${field}.name`)}
        />
        <Select
          label={texts.sentValue}
          value={one.input === null ? SAME : String(one.input)}
          onChange={(value) => set({ input: value === SAME ? null : Number(value) })}
          options={[
            ...inputs.map(({ id }) => ({ value: String(id), label: nameOf(id) })),
            { value: SAME, label: texts.sameText },
          ]}
          disabled={readOnly}
          error={one.input === null ? null : problem(`${field}.value`)}
        />
        {one.input === null && (
          <TextInput
            label={texts.text}
            value={one.text}
            onChange={(text) => set({ text })}
            readOnly={readOnly}
            error={problem(`${field}.value`)}
          />
        )}
        {!readOnly && (
          <RemoveButton
            name={one.name}
            onClick={() => change({ sent: sent.filter(({ id }) => id !== one.id) })}
          />
        )}
      </div>
    );
  };
  return (
    <section className="card stack tight" aria-label={texts.sent}>
      <div>
        <h2>{texts.sent}</h2>
        <p className="muted">{texts.sentHelp}</p>
      </div>
      <div className="service-line">
        <Select
          label={texts.method}
          value={method}
          onChange={(value) => change({ method: value as ServiceMethod })}
          options={METHODS.map((value) => ({ value, label: value }))}
          disabled={readOnly}
        />
        <div className="service-wide">
          <TextInput
            label={texts.address}
            value={address}
            onChange={(value) => change({ address: value })}
            readOnly={readOnly}
            inputMode="url"
            spellCheck={false}
            placeholder="https://"
            help={texts.addressHelp}
            error={problem("definition.address")}
          />
        </div>
        {hasBody(method) && (
          <Select
            label={texts.body}
            value={body}
            onChange={(value) => change({ body: value as ServiceBody })}
            options={(["json", "form"] as ServiceBody[]).map((value) => ({
              value,
              label: texts.bodies[value],
            }))}
            disabled={readOnly}
          />
        )}
      </div>
      {sent.map(line)}
      <Problem text={problem("definition.sent")} />
      {!readOnly && sent.length < MAX.sent && (
        <AddButton
          onClick={() => {
            // The next thing that is given and that nothing sends yet.
            const input = inputs.find(({ id }) => !sent.some((one) => one.input === id));
            const place = hasBody(method) ? "body" : "query";
            const made = { id: nextId(sent), name: "", input: input?.id ?? null, text: "" };
            change({ sent: [...sent, { ...made, place }] });
          }}
        >
          {texts.addSent}
        </AddButton>
      )}
    </section>
  );
}

export function Kept({
  settings,
  change,
  readOnly,
  problem,
  trial,
  onKeep,
}: PartProps & {
  /** What came of the last call, if there was one. */
  trial: ServiceTrial | null;
  onKeep: (received: ServiceReceived) => void;
}) {
  const { outputs, rows, several, effect } = settings;
  const texts = t.services;
  const left = trial && !readOnly ? offered(trial, outputs) : [];
  const line = (output: DraftOutput, index: number) => {
    const field = `definition.outputs[${index}]`;
    const set = (more: Partial<DraftOutput>) =>
      change({ outputs: replaced(outputs, output.id, more) });
    return (
      <div key={output.id} className="service-line">
        <Names
          part={output}
          field={field}
          onChange={(labels) => set({ labels })}
          readOnly={readOnly}
          problem={problem}
        />
        <TextInput
          label={texts.from}
          value={written(output.path)}
          onChange={(path) => set({ path: pathOf(path) })}
          readOnly={readOnly}
          spellCheck={false}
          error={problem(`${field}.path`)}
        />
        {effect === "changes" && (
          <TextInput
            label={texts.example}
            value={output.example}
            onChange={(example) => set({ example })}
            readOnly={readOnly}
            error={problem(`${field}.example`)}
          />
        )}
        {!readOnly && (
          <RemoveButton
            name={named(output.labels)}
            onClick={() => change({ outputs: outputs.filter(({ id }) => id !== output.id) })}
          />
        )}
      </div>
    );
  };
  return (
    <section className="card stack tight" aria-label={texts.kept}>
      <div>
        <h2>{texts.kept}</h2>
        <p className="muted">{outputs.length > 0 ? texts.keptHelp : texts.keptFirst}</p>
      </div>
      {(several || rows.length > 0) && (
        <TextInput
          label={several ? texts.rows : texts.row}
          optional
          value={written(rows)}
          onChange={(path) => change({ rows: pathOf(path) })}
          readOnly={readOnly}
          spellCheck={false}
          help={texts.rowsHelp}
          error={problem("definition.rows")}
        />
      )}
      {outputs.map(line)}
      <Problem text={problem("definition.outputs")} />
      {left.length > 0 && (
        <section className="stack tight" aria-label={texts.received}>
          <p>{texts.received}</p>
          <ul className="service-received">
            {left.map((received) => (
              <li key={written(received.path)}>
                <button
                  type="button"
                  className="service-pick"
                  aria-disabled={outputs.length >= MAX.outputs || undefined}
                  onClick={() => outputs.length < MAX.outputs && onKeep(received)}
                >
                  <Icon name="plus" size={14} />
                  <code>{written(received.path)}</code>
                  <span className="muted">{received.sample}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {!readOnly && outputs.length < MAX.outputs && (
        <AddButton
          onClick={() =>
            change({
              outputs: [
                ...outputs,
                { id: nextId(outputs), key: null, labels: {}, path: [], example: "" },
              ],
            })
          }
        >
          {texts.addOutput}
        </AddButton>
      )}
    </section>
  );
}
