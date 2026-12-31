import type { GuardComparison } from "../../api/types/GuardComparison.ts";
import type { GuardInformation } from "../../api/types/GuardInformation.ts";
import type { GuardQuantity } from "../../api/types/GuardQuantity.ts";
import type { Matching } from "../../api/types/Matching.ts";
import { Fragment, type ReactNode, useState } from "react";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { sortedByName } from "../../core/countryList.ts";
import type { GuardOutcome } from "../../api/types/GuardOutcome.ts";
import { Button, Checkbox, Dialog } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { keyOptions } from "../schemas/valueTree.ts";
import {
  type About,
  alike,
  canCompare,
  type Draft,
  type FieldDraft,
  fieldDraft,
  type GroupDraft,
  comparisonText,
  comparesTexts,
  informationOf,
  isAlone,
  type Known,
  MAX_LEVELS,
  newField,
  newGroup,
  newRelated,
  type RelatedDraft,
  relationOf,
  targetOf,
} from "./definition.ts";

/** What every level needs. */
interface Context {
  known: Known;
  /** Type of the other record that the guard compares with. */
  other: string | null;
  readOnly: boolean;
  /** Last answer of the server, shown next to what is to blame. */
  error: unknown;
  /** Type of record, such as « compte ». */
  one: string;
}

interface Option {
  value: string;
  label: string;
}

/** A list without any visible label: the sentence that it is in tells what it is. */
function Pick({
  label,
  value,
  options,
  onChange,
  readOnly,
  empty,
}: {
  label: string;
  value: string;
  options: Option[];
  onChange: (value: string) => void;
  readOnly: boolean;
  /** Shown until something is chosen. */
  empty?: string;
}) {
  return (
    <select
      aria-label={label}
      value={value}
      disabled={readOnly}
      onChange={(event) => onChange(event.target.value)}
    >
      {empty !== undefined && !value && <option value="">{empty}</option>}
      {options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

function MatchingPick(props: {
  value: Matching;
  onChange: (value: Matching) => void;
  readOnly: boolean;
}) {
  const texts = t.guards;
  return (
    <Pick
      {...props}
      label={texts.matching}
      options={[
        { value: "all", label: texts.all },
        { value: "any", label: texts.any },
      ]}
      onChange={(value) => props.onChange(value as Matching)}
    />
  );
}

/** A group of conditions, and what can be added to it. */
export function Group({
  about,
  draft,
  onChange,
  path,
  outcome,
  level = 1,
  onRemove,
  ...context
}: Context & {
  about: About;
  draft: GroupDraft;
  onChange: (draft: GroupDraft) => void;
  /** Where it is, in the words of the server. */
  path: string;
  /** On the record that it is tried on. */
  outcome?: GuardOutcome | undefined;
  level?: number;
  onRemove?: () => void;
}) {
  const { readOnly, error } = context;
  const texts = t.guards;
  const add = (condition: Draft) =>
    onChange({ ...draft, conditions: [...draft.conditions, condition] });
  return (
    <fieldset className="guard-group">
      <legend className="visually-hidden">{texts.group}</legend>
      {level === 1 && draft.conditions.length === 0 ? (
        <p className="muted">{texts.when}</p>
      ) : (
        <Line
          onRemove={readOnly ? undefined : onRemove}
          name={texts.group}
          met={level > 1 ? outcome?.met : undefined}
        >
          <MatchingPick
            value={draft.matching}
            onChange={(matching) => onChange({ ...draft, matching })}
            readOnly={readOnly}
          />
        </Line>
      )}
      <Problem error={error} path={path} />
      <List
        {...context}
        about={about}
        conditions={draft.conditions}
        outcomes={outcome?.conditions}
        onChange={(conditions) => onChange({ ...draft, conditions })}
        path={path}
        level={level}
      />
      {!readOnly && (
        <div className="row">
          <Button onClick={() => add(newField(about))}>
            <Icon name="plus" /> {texts.addInside(context.one)}
          </Button>
          {about.relations.length > 0 && (
            <Button onClick={() => add(newRelated(about))}>
              <Icon name="plus" /> {texts.addRelated}
            </Button>
          )}
          {level < MAX_LEVELS && (
            <Button onClick={() => add(newGroup(about))}>
              <Icon name="plus" /> {texts.addGroup}
            </Button>
          )}
        </div>
      )}
    </fieldset>
  );
}

function List({
  about,
  conditions,
  outcomes,
  onChange,
  path,
  level,
  ...context
}: Context & {
  about: About;
  conditions: Draft[];
  outcomes?: GuardOutcome[] | undefined;
  onChange: (conditions: Draft[]) => void;
  path: string;
  level: number;
}) {
  if (conditions.length === 0) return null;
  return (
    <ul className="stack tight">
      {conditions.map((condition, index) => {
        const props = {
          ...context,
          about,
          path: `${path}.conditions[${index}]`,
          outcome: outcomes?.[index],
          onRemove: () => onChange(conditions.filter((other) => other !== condition)),
        };
        const replace = (changed: FieldDraft | GroupDraft | RelatedDraft) =>
          onChange(
            conditions.map((other) =>
              other === condition ? ({ ...condition, ...changed } as Draft) : other,
            ),
          );
        return (
          <li key={condition.id}>
            {condition.type === "field" ? (
              <Field {...props} draft={condition} onChange={replace} />
            ) : condition.type === "group" ? (
              <Group {...props} draft={condition} onChange={replace} level={level + 1} />
            ) : (
              <Related {...props} draft={condition} onChange={replace} />
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** The choices of a condition, and what takes it away. */
function Line({
  children,
  name,
  met,
  onRemove,
}: {
  children: ReactNode;
  name: string;
  /** By the record that it is tried on, if there is one. */
  met?: boolean | undefined;
  onRemove: (() => void) | undefined;
}) {
  return (
    <div className="guard-line">
      {met !== undefined && (
        <span className={met ? "guard-mark met" : "guard-mark"}>
          {met ? <Icon name="check" size={16} /> : <span aria-hidden="true">✕</span>}
          <span className="visually-hidden">{met ? t.guards.met : t.guards.notMet}</span>
        </span>
      )}
      {children}
      {onRemove && (
        <button
          type="button"
          className="guard-remove"
          onClick={onRemove}
          aria-label={t.common.removeThis(name)}
          title={t.common.remove}
        >
          ×
        </button>
      )}
    </div>
  );
}

/** What the server refused there: the condition itself, or one of its parts. */
function Problem({ error, path, parts = [] }: { error: unknown; path: string; parts?: string[] }) {
  const all = [path, ...parts.map((part) => `${path}.${part}`)];
  const problem = all.map((one) => problemOf(error, one)).find(Boolean);
  return problem ? (
    <span role="alert" className="error">
      {problem}
    </span>
  ) : null;
}

interface ConditionProps<Of> extends Context {
  about: About;
  draft: Of;
  onChange: (draft: Of) => void;
  path: string;
  outcome: GuardOutcome | undefined;
  onRemove: () => void;
}

const FROM_OTHER = "other";

function Field({
  about,
  draft,
  onChange,
  path,
  outcome,
  onRemove,
  known,
  other,
  readOnly,
  error,
}: ConditionProps<FieldDraft>) {
  const texts = t.guards;
  const information = informationOf(about, draft.field);
  // One put away stays on the guards that have it.
  const offered = about.information.filter(({ archived, key }) => !archived || key === draft.field);
  const theirs = other && information ? alike(known, other, information) : [];
  const comparisons = information?.comparisons ?? [];
  // One that a list had before it could have several values, or a single one.
  const kept = comparisons.includes(draft.is) ? [] : [draft.is];
  return (
    <>
      <Line
        onRemove={readOnly ? undefined : onRemove}
        name={information ? named(information.labels) : draft.field}
        met={outcome?.met}
      >
        <Pick
          label={texts.information}
          value={draft.field}
          readOnly={readOnly}
          options={[
            ...(information ? [] : [{ value: draft.field, label: draft.field }]),
            ...offered.map(({ key, labels }) => ({ value: key, label: named(labels) })),
          ]}
          onChange={(key) => onChange(fieldDraft(informationOf(about, key)!))}
        />
        <Pick
          label={texts.comparison}
          value={draft.is}
          readOnly={readOnly}
          options={[...kept, ...comparisons].map((is) => ({
            value: is,
            label: comparisonText(information, is),
          }))}
          onChange={(value) => {
            const is = value as GuardComparison;
            const values = is === "one_of" ? draft.values.filter(Boolean) : draft.values;
            onChange({ ...draft, is, values, other: canCompare(is) ? draft.other : null });
          }}
        />
        {theirs.length > 0 && canCompare(draft.is) && (
          <Pick
            label={texts.comparedWith}
            value={draft.other === null ? "value" : FROM_OTHER}
            readOnly={readOnly}
            options={[
              { value: "value", label: texts.thisValue },
              { value: FROM_OTHER, label: texts.otherRecord },
            ]}
            onChange={(from) =>
              onChange({ ...draft, other: from === FROM_OTHER ? theirs[0]!.key : null })
            }
          />
        )}
        {draft.other !== null ? (
          <Pick
            label={texts.otherInformation}
            value={draft.other}
            readOnly={readOnly}
            options={theirs.map(({ key, labels }) => ({ value: key, label: named(labels) }))}
            onChange={(key) => onChange({ ...draft, other: key })}
          />
        ) : (
          information &&
          !isAlone(draft.is) && (
            <Value
              known={known}
              information={information}
              draft={draft}
              readOnly={readOnly}
              onChange={(values) => onChange({ ...draft, values })}
            />
          )
        )}
        {comparesTexts(information, draft.is) && (
          <>
            <Checkbox
              label={texts.caseSensitive}
              checked={draft.caseSensitive}
              disabled={readOnly}
              onChange={(caseSensitive) => onChange({ ...draft, caseSensitive })}
            />
            <Checkbox
              label={texts.accentSensitive}
              checked={draft.accentSensitive}
              disabled={readOnly}
              onChange={(accentSensitive) => onChange({ ...draft, accentSensitive })}
            />
          </>
        )}
      </Line>
      <Problem error={error} path={path} parts={["field", "is", "value", "other"]} />
    </>
  );
}

/** The values that can be chosen. One put away stays where it is. */
function optionsOf(known: Known, information: GuardInformation, current?: string): Option[] | null {
  switch (information.kind) {
    case "boolean":
      return [
        { value: "true", label: t.common.yes },
        { value: "false", label: t.common.no },
      ];
    case "choice":
      return information.choices.map(({ key, labels }) => ({ value: key, label: named(labels) }));
    case "country":
      return sortedByName(known.countries).map(({ iso2, names }) => ({
        value: iso2,
        label: named(names),
      }));
    case "list":
    case "tree": {
      const list = known.lists.find(({ key }) => key === information.list);
      return keyOptions(list?.values ?? [], current);
    }
    default:
      return null;
  }
}

function Value({
  known,
  information,
  draft: { is, values },
  onChange,
  readOnly,
}: {
  known: Known;
  information: GuardInformation;
  draft: FieldDraft;
  onChange: (values: string[]) => void;
  readOnly: boolean;
}) {
  const texts = t.guards;
  const options = optionsOf(known, information, values[0]);
  if (options && is === "one_of") {
    const nameOf = (value: string) =>
      optionsOf(known, information, value)?.find((option) => option.value === value)?.label ?? value;
    const left = (optionsOf(known, information) ?? []).filter(
      ({ value }) => !values.includes(value),
    );
    return (
      <>
        {values.length > 0 && (
          <ul className="chosen">
            {values.map((value) => (
              <li key={value}>
                {nameOf(value)}
                {!readOnly && (
                  <button
                    type="button"
                    aria-label={t.common.removeThis(nameOf(value))}
                    onClick={() => onChange(values.filter((other) => other !== value))}
                  >
                    ×
                  </button>
                )}
              </li>
            ))}
          </ul>
        )}
        {!readOnly && left.length > 0 && (
          <Pick
            label={texts.value}
            value=""
            empty={texts.choose}
            readOnly={false}
            options={left}
            onChange={(value) => onChange([...values, value])}
          />
        )}
      </>
    );
  }
  if (options) {
    return (
      <Pick
        label={texts.value}
        value={values[0] ?? ""}
        empty={texts.choose}
        readOnly={readOnly}
        options={options}
        onChange={(value) => onChange([value])}
      />
    );
  }
  if (is === "one_of") {
    // There is always one more to fill, if needed.
    const typed = readOnly ? values : [...values, ""];
    return typed.map((value, index) => (
      // Only their places tell them apart.
      // oxlint-disable-next-line react/no-array-index-key
      <Fragment key={index}>
        {index > 0 && <span>{texts.or}</span>}
        <input
          aria-label={texts.value}
          autoComplete="off"
          readOnly={readOnly}
          value={value}
          onChange={(event) => onChange(typed.with(index, event.target.value).filter(Boolean))}
        />
      </Fragment>
    ));
  }
  const input = (index: number, label: string) => (
    <input
      aria-label={label}
      type={information.kind === "date" ? "date" : "text"}
      {...(information.kind === "date" && { max: "9999-12-31" })}
      inputMode={information.kind === "number" ? "decimal" : undefined}
      autoComplete="off"
      readOnly={readOnly}
      value={values[index] ?? ""}
      onChange={(event) => {
        const typed = [values[0] ?? "", values[1] ?? ""];
        typed[index] = event.target.value;
        onChange(typed);
      }}
    />
  );
  if (is !== "between") return input(0, texts.value);
  return (
    <>
      {input(0, texts.from)}
      <span>{texts.and}</span>
      {input(1, texts.to)}
    </>
  );
}

/** Records that a relation leads to, and what one of them has to be. */
function Related({
  about,
  draft,
  onChange,
  path,
  outcome,
  onRemove,
  ...context
}: ConditionProps<RelatedDraft>) {
  const { readOnly, error } = context;
  const texts = t.guards;
  const [next, setNext] = useState<string | null>(null);
  const relation = relationOf(about, draft.relation);
  const target = targetOf(about, draft.relation);
  const one = relation ? named(relation.one).toLocaleLowerCase() : "";
  const change = (relation: string) => onChange({ ...draft, relation, conditions: [] });
  return (
    <fieldset className="guard-related">
      <legend>{texts.related}</legend>
      <Line onRemove={readOnly ? undefined : onRemove} name={texts.related} met={outcome?.met}>
        <Pick
          label={texts.quantity}
          value={draft.quantity}
          readOnly={readOnly}
          options={(["some", "none", "at_least"] satisfies GuardQuantity[]).map((value) => ({
            value,
            label: texts.quantities[value],
          }))}
          onChange={(quantity) => onChange({ ...draft, quantity: quantity as GuardQuantity })}
        />
        {draft.quantity === "at_least" && (
          <input
            className="short"
            aria-label={texts.least}
            inputMode="numeric"
            autoComplete="off"
            readOnly={readOnly}
            value={draft.least}
            onChange={(event) => onChange({ ...draft, least: event.target.value })}
          />
        )}
        <Pick
          label={texts.relation}
          value={draft.relation}
          readOnly={readOnly}
          options={about.relations.map(({ key, labels }) => ({ value: key, label: named(labels) }))}
          // The conditions inside are about something else.
          onChange={(key) => (draft.conditions.length > 0 ? setNext(key) : change(key))}
        />
      </Line>
      {outcome && outcome.found !== null && (
        <p className={outcome.met ? "muted" : "error"}>
          {draft.conditions.length > 0
            ? texts.foundMatching(outcome.found, outcome.matching ?? 0)
            : texts.found(outcome.found)}
        </p>
      )}
      <Problem error={error} path={path} parts={["relation", "least"]} />
      {draft.conditions.length > 0 && (
        <div className="guard-line">
          <span>{texts.sameOne(one)}</span>
          <MatchingPick
            value={draft.matching}
            onChange={(matching) => onChange({ ...draft, matching })}
            readOnly={readOnly}
          />
        </div>
      )}
      <List
        {...context}
        about={target}
        conditions={draft.conditions}
        onChange={(conditions) => onChange({ ...draft, conditions })}
        path={path}
        level={MAX_LEVELS}
      />
      {!readOnly && relation && (
        <div className="row">
          <Button
            onClick={() =>
              onChange({ ...draft, conditions: [...draft.conditions, newField(target)] })
            }
          >
            <Icon name="plus" /> {texts.addInside(one)}
          </Button>
        </div>
      )}
      {next !== null && (
        <Dialog title={texts.changeRelation} onClose={() => setNext(null)}>
          <p>{texts.changeRelationHelp}</p>
          <div className="row">
            <Button onClick={() => setNext(null)}>{t.common.cancel}</Button>
            <Button
              primary
              onClick={() => {
                change(next);
                setNext(null);
              }}
            >
              {t.common.change}
            </Button>
          </div>
        </Dialog>
      )}
    </fieldset>
  );
}
