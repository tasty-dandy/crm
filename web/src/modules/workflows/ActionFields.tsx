/** In the middle of a workflow: what an action gives to each field, and where it comes from. */
import { useId, useState } from "react";
import type { ComposeTarget } from "../../api/types/ComposeTarget.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { TextPart } from "../../api/types/TextPart.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { countryOptions } from "../../core/countryList.ts";
import { useCountries } from "../../core/countries.ts";
import { useTeams } from "../../core/queries.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, LoadFailure, Loading, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { readNumber, typedNumber } from "../schemas/numbers.ts";
import { RequiredMark } from "../../property-grid/index.ts";
import { useLists } from "../schemas/queries.ts";
import { keyOptions } from "../schemas/valueTree.ts";
import {
  type Counted,
  countedBy,
  CREATE,
  datesOf,
  firstFill,
  FOLLOWED,
  isMissing,
  isOutside,
  linksOf,
  insertablesOf,
  type Mode,
  modesOf,
  type Place,
  type Source,
  SEND,
  START,
  sourcesOf,
} from "./actions.ts";
import { Cases, type Guards } from "./Cases.tsx";
import { Composer, holeName, type Insertable } from "./Composer.tsx";
import type { DraftAction } from "./draft.ts";
import { Example, type ExampleRecord } from "./Example.tsx";
import { useServiceFields } from "./queries.ts";
import { TeamFill } from "./TeamFill.tsx";
import { canTry, isBlank, isComposed } from "./texts.ts";

export function ActionFields({
  action,
  moment,
  places,
  objects: all,
  guards,
  step,
  example,
  readOnly,
  warning,
  problem,
  onChange,
  onLeave,
}: {
  action: DraftAction;
  moment: WorkflowMoment;
  /** The records that it can use. */
  places: Place[];
  /** All of them, with their names. */
  objects: WidgetObject[];
  guards: Guards;
  /** Name of the step where it is. */
  step: Labels;
  /** To try the texts on. `null` if there is none to choose. */
  example: ExampleRecord | null;
  readOnly: boolean;
  /** What may not go as foreseen, without keeping it from being saved. */
  warning: string | null;
  /** Why the server refuses the value of a field, or a part of it: « name.text[1] ». */
  problem: (field: string) => string | null;
  onChange: (values: DraftAction["values"]) => void;
  /** Goes to the page of a guard, for a case of this field. */
  onLeave: (path: string, field: string, rank: number) => void;
}) {
  const texts = t.workflows;
  const title = useId();
  const [own] = useServiceFields(action.service, [action.context]);
  const objects = [
    ...new Set(places.filter(({ fields }) => !fields).map(({ object }) => object)),
  ];
  const there = useServiceFields(CREATE, objects.map((object) => ({ object })));
  if (!own!.data || there.some(({ isPending }) => isPending)) {
    // Something it works on may be gone: the grid says it.
    return own!.error ? (
      <LoadFailure error={own!.error} retry={() => void own!.refetch()} />
    ) : (
      <Loading />
    );
  }
  const known = Object.fromEntries(objects.map((object, place) => [object, there[place]!.data ?? []]));
  const insertables = insertablesOf(places, known, moment, all);
  const { service, context } = action;
  const set = (key: string, fill: PresetFill | null) => {
    const { [key]: _, ...others } = action.values;
    onChange(fill ? { ...others, [key]: fill } : others);
  };
  // Nobody chooses the record that follows the workflow, but for an automation to start.
  const shown = own!.data.filter(({ key }) => {
    const fill = action.values[key];
    return !(
      ![CREATE, START].includes(action.service) &&
      key === "record" &&
      fill?.mode === "link" &&
      fill.source === FOLLOWED
    );
  });
  const sends = service === SEND;
  const empty = () => {
    if (sends) return t.buttons.leftEmpty;
    return isOutside(service) ? texts.leftOut : texts.leftEmpty;
  };
  const missing = shown.filter((field) => isMissing(field, action.values[field.key]));
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{sends ? t.buttons.values : texts.fieldsTitle}</h2>
      {sends && <p className="muted">{shown.length > 0 ? texts.sending.record : texts.sending.noFields}</p>}
      {missing.length > 0 && !readOnly && (
        <p className="error">{texts.missing(missing.map(({ labels }) => named(labels)))}</p>
      )}
      {warning && <p className="warning">{warning}</p>}
      <fieldset disabled={readOnly} className="stack tight">
        {shown.map((field) => (
          <FieldFill
            key={field.key}
            field={field}
            fill={action.values[field.key]}
            moment={moment}
            places={places}
            sources={sourcesOf(field, places, known)}
            dates={datesOf(field, places, known)}
            problem={problem(field.key)}
            partProblem={(part) => problem(field.key + part)}
            insertables={insertables}
            guards={guards}
            counted={countedBy(action, field.key)}
            readOnly={readOnly}
            empty={empty()}
            trying={example && { example, step, into: { service, context, field: field.key } }}
            onChange={(fill) => set(field.key, fill)}
            onLeave={(path, rank) => onLeave(path, field.key, rank)}
          />
        ))}
      </fieldset>
      {shown.some(({ required }) => required) && <p className="muted">{texts.requiredHelp}</p>}
    </section>
  );
}

interface FillProps {
  field: ServiceField;
  fill: PresetFill | undefined;
  /** `null` outside of the steps of a workflow. */
  moment: WorkflowMoment | null;
  places: Place[];
  sources: Source[];
  /** Those that a date can be counted from. */
  dates: Source[];
  problem: string | null;
  /** Of a part of a text: « .text[1] ». */
  partProblem: (part: string) => string | null;
  insertables: Insertable[];
  guards: Guards;
  /** Where the records of each person are counted, if it can go to someone of a team. */
  counted: Counted | null;
  readOnly: boolean;
  /** What becomes of the field when nothing fills it. */
  empty: string;
  trying: { example: ExampleRecord; step: Labels; into: ComposeTarget } | null;
  onChange: (fill: PresetFill | null) => void;
  onLeave: (path: string, rank: number) => void;
}

/** A field: where its value comes from, then this value. */
export function FieldFill({ field, fill, moment, places, sources, dates, problem, onChange, ...others }: FillProps) {
  const texts = t.workflows;
  const mode: Mode = !fill ? "empty" : fill.mode === "days_after" ? "date" : fill.mode;
  const links = linksOf(field, places);
  const name = named(field.labels);
  const missing = isMissing(field, fill) ? t.reasons.required : null;
  const { partProblem, insertables, guards, counted, readOnly, trying, onLeave } = others;
  const teams = useTeams().data ?? [];
  /** The whole of a text, or one of its parts. */
  const ofText = (at: string, parts: TextPart[]) => (part: string) =>
    partProblem(at + part) ?? (part === "" && field.required && isBlank(parts) ? missing : null);
  return (
    <fieldset className={`workflow-fill ${isComposed(fill) || fill?.mode === "team" ? "wide" : ""}`} aria-label={name}>
      <strong>
        {name}
        {field.required && (
          <>
            <RequiredMark filled={missing === null} title={t.common.required} />
            <span className="visually-hidden"> {t.common.required}</span>
          </>
        )}
      </strong>
      <Select
        label={texts.comesFrom}
        value={mode}
        error={mode === "empty" ? (problem ?? missing) : null}
        options={modesOf(field, places, sources, mode, counted !== null && teams.length > 0).map((mode) => ({
          value: mode,
          label: texts.modes[mode],
        }))}
        onChange={(mode) => onChange(firstFill(mode as Mode, links, sources, teams[0]?.id))}
      />
      <div className="stack tight">
        {fill?.mode === "text" && (
          <Composer
            label={texts.texts.text}
            parts={fill.text}
            insertables={insertables}
            readOnly={readOnly}
            problem={(part) => (part ? null : problem) ?? ofText(".text", fill.text)(part)}
            onChange={(text) => onChange({ mode: "text", text })}
          />
        )}
        {fill?.mode === "cases" && (
          <Cases
            fill={fill}
            insertables={insertables}
            guards={guards}
            readOnly={readOnly}
            problem={(place) => {
              const branch = /^\.cases\[(\d+)\]\.text$/.exec(place);
              const parts = branch ? fill.cases[Number(branch[1])]!.text : fill.otherwise;
              return branch || place === ".otherwise" ? ofText(place, parts)("") : partProblem(place);
            }}
            onChange={onChange}
            onLeave={onLeave}
          />
        )}
        {fill?.mode === "team" && (
          <TeamFill
            fill={fill}
            teams={teams}
            counted={counted}
            guards={guards}
            readOnly={readOnly}
            problem={(part) => (part === ".team" ? problem : null) ?? partProblem(part)}
            onChange={onChange}
            onLeave={(path) => onLeave(path, 0)}
          />
        )}
        {isComposed(fill) && trying && (
          <Example
            record={trying.example}
            input={canTry(fill) ? { fill, step: trying.step, into: trying.into } : null}
            nameOf={(source) => holeName(insertables, source)}
          />
        )}
        {!fill && !field.required && <p className="muted">{others.empty}</p>}
        {fill?.mode === "constant" && (
          <Fixed
            field={field}
            value={fill.value}
            problem={problem ?? missing}
            onChange={(value) => onChange({ mode: "constant", value })}
          />
        )}
        {fill?.mode === "link" && (
          <Select
            label={texts.linkedTo}
            value={fill.source}
            error={problem}
            options={withCurrent(
              links.map(({ key, label }) => ({ value: key, label })),
              fill.source,
            )}
            onChange={(source) => onChange({ mode: "link", source })}
          />
        )}
        {fill?.mode === "copy" && (
          <Select
            label={texts.copiedFrom}
            value={fill.source}
            error={problem}
            options={withCurrent(
              sources.map(({ key, label, group }) => ({ value: key, label, group })),
              fill.source,
            )}
            onChange={(source) => onChange({ mode: "copy", source })}
          />
        )}
        {(fill?.mode === "date" || fill?.mode === "days_after") && (
          <div className="workflow-days">
            <TextInput
              label={texts.days}
              type="number"
              min={0}
              value={String(fill.days)}
              error={problem}
              onChange={(days) => onChange({ ...fill, days: Math.max(0, Math.trunc(Number(days))) })}
            />
            <Select
              label={texts.daysAfter}
              value={fill.mode === "date" ? fill.since : fill.source}
              options={withCurrent(
                [
                  { value: "entered", label: moment ? texts.daysSince.entered : t.automations.sinceDone },
                  // It has not left it yet.
                  ...(moment === "exit" ? [{ value: "left", label: texts.daysSince.left }] : []),
                  ...dates.map(({ key, label, group }) => ({ value: key, label, group })),
                ],
                fill.mode === "date" ? fill.since : fill.source,
              )}
              onChange={(from) =>
                onChange(
                  from === "entered" || from === "left"
                    ? { mode: "date", days: fill.days, since: from }
                    : { mode: "days_after", days: fill.days, source: from },
                )
              }
            />
          </div>
        )}
      </div>
    </fieldset>
  );
}

/** What was chosen stays, even if it cannot be any more: the server says why. */
const withCurrent = <Option extends { value: string; label: string }>(
  options: Option[],
  current: string,
): (Option | { value: string; label: string })[] =>
  options.some(({ value }) => value === current)
    ? options
    : [{ value: current, label: current ? t.workflows.notThere : t.workflows.toChoose }, ...options];

interface FixedProps {
  field: ServiceField;
  value: JsonValue;
  problem: string | null;
  onChange: (value: JsonValue) => void;
}

/** A value that is always the same: one, or as many as one wants. */
export function Fixed({ field, value, problem, onChange }: FixedProps) {
  if (!field.multiple) {
    return (
      <OneValue field={field} label={t.presets.value} value={value} problem={problem} onChange={onChange} />
    );
  }
  const items = Array.isArray(value) ? value : [];
  const label = (rank: number) => `${t.presets.value} ${rank + 1}`;
  return (
    <>
      {items.map((item, rank) => (
        // Items have no identity of their own.
        // oxlint-disable-next-line react/no-array-index-key
        <div key={rank} className="row">
          <OneValue
            field={field}
            label={label(rank)}
            value={item}
            problem={rank === 0 ? problem : null}
            onChange={(changed) => onChange(items.with(rank, changed))}
          />
          <Button
            aria-label={t.common.removeThis(label(rank))}
            onClick={() => onChange(items.toSpliced(rank, 1))}
          >
            {t.common.remove}
          </Button>
        </div>
      ))}
      {items.length === 0 && problem && <p className="error">{problem}</p>}
      <div>
        <Button
          aria-label={t.schemas.addTo(named(field.labels))}
          onClick={() => onChange([...items, null])}
        >
          <Icon name="plus" size={16} /> {t.schemas.addValue}
        </Button>
      </div>
    </>
  );
}

/** A single value of a field, whatever holds it. */
export function OneValue({ field, label, value, problem, onChange }: FixedProps & { label: string }) {
  const lists = useLists().data ?? [];
  const countries = useCountries().data ?? [];
  const text = value === null ? "" : String(value);
  const options = () => {
    switch (field.type) {
      case "boolean":
        return [
          { value: "true", label: t.common.yes },
          { value: "false", label: t.common.no },
        ];
      case "choice":
        return field.choices.map(({ key, labels }) => ({ value: key, label: named(labels) }));
      case "country":
        return countryOptions(countries, text).filter(({ value }) => value);
      case "list":
        return keyOptions(lists.find(({ key }) => key === field.list)?.values ?? [], text);
      default:
        return null;
    }
  };
  const possible = options();
  if (possible) {
    return (
      <Select
        label={label}
        value={text}
        error={problem}
        options={[{ value: "", label: t.workflows.toChoose }, ...possible]}
        onChange={(chosen) =>
          onChange(!chosen ? null : field.type === "boolean" ? chosen === "true" : chosen)
        }
      />
    );
  }
  if (field.type === "number") {
    return <NumberInput label={label} value={value} error={problem} onChange={onChange} />;
  }
  return (
    <TextInput
      label={label}
      value={text}
      error={problem}
      autoComplete="off"
      {...(field.type === "date" && { type: "date", max: "9999-12-31" })}
      onChange={(typed) => onChange(typed || null)}
    />
  );
}

/** Keeps what is typed: « 1, » is on its way to be a number. */
function NumberInput({
  label,
  value,
  error,
  onChange,
}: {
  label: string;
  value: JsonValue;
  error: string | null;
  onChange: (value: JsonValue) => void;
}) {
  const [typed, setTyped] = useState(() =>
    typeof value === "number" ? typedNumber(value) : String(value ?? ""),
  );
  return (
    <TextInput
      label={label}
      value={typed}
      error={error}
      inputMode="decimal"
      autoComplete="off"
      onChange={(text) => {
        setTyped(text);
        onChange(text.trim() ? (readNumber(text) ?? text) : null);
      }}
    />
  );
}
