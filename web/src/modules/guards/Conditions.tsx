import type { ReactNode } from "react";
import type { GuardComparison } from "../../api/types/GuardComparison.ts";
import type { GuardInformation } from "../../api/types/GuardInformation.ts";
import type { GuardQuantity } from "../../api/types/GuardQuantity.ts";
import type { Matching } from "../../api/types/Matching.ts";
import { useState } from "react";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { keyOptions } from "../schemas/valueTree.ts";
import {
  alike,
  canCompare,
  type Draft,
  type FieldDraft,
  fieldDraft,
  type GroupDraft,
  informationOf,
  isAlone,
  type Known,
  MAX_LEVELS,
  newField,
  newGroup,
  newRelated,
  type RelatedDraft,
  targetOf,
  typeOf,
} from "./definition.ts";

/** What every level needs. */
interface Context {
  known: Known;
  /** Type of the other record that the guard compares with. */
  other: string | null;
  readOnly: boolean;
  /** Last answer of the server, shown next to what is to blame. */
  error: unknown;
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
  object,
  draft,
  onChange,
  path,
  level = 1,
  onRemove,
  ...context
}: Context & {
  object: string;
  draft: GroupDraft;
  onChange: (draft: GroupDraft) => void;
  /** Where it is, in the words of the server. */
  path: string;
  level?: number;
  onRemove?: () => void;
}) {
  const { known, readOnly, error } = context;
  const type = typeOf(known, object);
  const texts = t.guards;
  const add = (condition: Draft) =>
    onChange({ ...draft, conditions: [...draft.conditions, condition] });
  return (
    <fieldset className="guard-group">
      <legend className="visually-hidden">{texts.group}</legend>
      <Line onRemove={readOnly ? undefined : onRemove} name={texts.group}>
        <MatchingPick
          value={draft.matching}
          onChange={(matching) => onChange({ ...draft, matching })}
          readOnly={readOnly}
        />
      </Line>
      <Problem error={error} path={path} />
      <List
        {...context}
        object={object}
        conditions={draft.conditions}
        onChange={(conditions) => onChange({ ...draft, conditions })}
        path={path}
        level={level}
      />
      {!readOnly && type && (
        <div className="row">
          <Button onClick={() => add(newField(known, object))}>
            <Icon name="plus" /> {texts.addField}
          </Button>
          {type.relations.length > 0 && (
            <Button onClick={() => add(newRelated(known, object))}>
              <Icon name="plus" /> {texts.addRelated}
            </Button>
          )}
          {level < MAX_LEVELS && (
            <Button onClick={() => add(newGroup(known, object))}>
              <Icon name="plus" /> {texts.addGroup}
            </Button>
          )}
        </div>
      )}
    </fieldset>
  );
}

function List({
  object,
  conditions,
  onChange,
  path,
  level,
  ...context
}: Context & {
  object: string;
  conditions: Draft[];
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
          object,
          path: `${path}.conditions[${index}]`,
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
  onRemove,
}: {
  children: ReactNode;
  name: string;
  onRemove: (() => void) | undefined;
}) {
  return (
    <div className="guard-line">
      {children}
      {onRemove && (
        <button type="button" className="link" onClick={onRemove} aria-label={t.common.removeThis(name)}>
          {t.common.remove}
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
  object: string;
  draft: Of;
  onChange: (draft: Of) => void;
  path: string;
  onRemove: () => void;
}

const FROM_OTHER = "other";

function Field({
  object,
  draft,
  onChange,
  path,
  onRemove,
  known,
  other,
  readOnly,
  error,
}: ConditionProps<FieldDraft>) {
  const texts = t.guards;
  const information = informationOf(known, object, draft.field);
  const all = typeOf(known, object)?.information ?? [];
  // One put away stays on the guards that have it.
  const offered = all.filter(({ archived, key }) => !archived || key === draft.field);
  const theirs = other && information ? alike(known, other, information) : [];
  return (
    <>
      <Line
        onRemove={readOnly ? undefined : onRemove}
        name={information ? named(information.labels) : draft.field}
      >
        <Pick
          label={texts.information}
          value={draft.field}
          readOnly={readOnly}
          options={[
            ...(information ? [] : [{ value: draft.field, label: draft.field }]),
            ...offered.map(({ key, labels }) => ({ value: key, label: named(labels) })),
          ]}
          onChange={(key) => onChange(fieldDraft(informationOf(known, object, key)!))}
        />
        <Pick
          label={texts.comparison}
          value={draft.is}
          readOnly={readOnly}
          options={(information?.comparisons ?? [draft.is]).map((is) => ({
            value: is,
            label: texts.comparisons[is],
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
  if (is === "one_of") {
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
  const options = optionsOf(known, information, values[0]);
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
  object,
  draft,
  onChange,
  path,
  onRemove,
  ...context
}: ConditionProps<RelatedDraft>) {
  const { known, readOnly, error } = context;
  const texts = t.guards;
  const [next, setNext] = useState<string | null>(null);
  const relations = typeOf(known, object)?.relations ?? [];
  const target = targetOf(known, object, draft.relation);
  const type = typeOf(known, target);
  const one = type ? named(type.one).toLocaleLowerCase() : "";
  const change = (relation: string) => onChange({ ...draft, relation, conditions: [] });
  return (
    <fieldset className="guard-related">
      <legend>{texts.related}</legend>
      <Line onRemove={readOnly ? undefined : onRemove} name={texts.related}>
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
          options={relations.map(({ key, labels }) => ({ value: key, label: named(labels) }))}
          // The conditions inside are about something else.
          onChange={(relation) =>
            draft.conditions.length > 0 ? setNext(relation) : change(relation)
          }
        />
      </Line>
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
        object={target}
        conditions={draft.conditions}
        onChange={(conditions) => onChange({ ...draft, conditions })}
        path={path}
        level={MAX_LEVELS}
      />
      {!readOnly && type && (
        <div className="row">
          <Button
            onClick={() =>
              onChange({ ...draft, conditions: [...draft.conditions, newField(known, target)] })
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
