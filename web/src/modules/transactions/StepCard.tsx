import { useId } from "react";
import { ApiError } from "../../api/error.ts";
import type { TransactionAction } from "../../api/types/TransactionAction.ts";
import type { TransactionMissing } from "../../api/types/TransactionMissing.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { columnName, named } from "../../i18n/names.ts";
import { Button, Select } from "../../ui/controls.tsx";
import { Code, type Proposal } from "../../ui/code/index.tsx";
import { Icon } from "../../ui/Icon.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeFields } from "../schemas/values.ts";
import { MESSAGE_FIELDS } from "../../api/types/catalogue.ts";
import { checks, proposalsFor, type Readable } from "./proposals.ts";
import { type Draft, EVENT, gives, IN_CHARGE, isKey, NAME, stepName, type Target, writable } from "./steps.ts";

interface Props {
  steps: Draft[];
  index: number;
  targets: Target[];
  schemas: ExtendedSchema[];
  /** What the message has, as the contract tells. */
  message: Readable[];
  readOnly: boolean;
  /** Of the last save. */
  error: unknown;
  /** The step that makes or finds the record of its rows. */
  parent: number | null;
  onChange: (step: Partial<Draft>) => void;
  onRemove: () => void;
  onMove: (to: number) => void;
  /** The script to start with in another table. */
  restart: (table: string) => string;
}

const ACTIONS: TransactionAction[] = ["upsert", "add", "modify", "delete"];
const MISSING: TransactionMissing[] = ["keep", "delete"];

export function StepCard({
  steps,
  index,
  targets,
  schemas,
  message,
  readOnly,
  error,
  parent,
  onChange,
  onRemove,
  onMove,
  restart,
}: Props) {
  const texts = t.transactions;
  const keyId = useId();
  const step = steps[index]!;
  const rank = index + 1;
  const target = targets.find(({ table }) => table === step.table);
  const nameOf = (table: string) => {
    const found = targets.find((one) => one.table === table);
    return found ? named(found.labels) : table;
  };
  const inRecord = Boolean(target?.parent);
  const deletes = step.action === "delete";
  const missing = (inRecord && !deletes && step.missing) || "keep";
  const fields = fieldsOf(schemas, step.table, target?.parent === null);
  const keys = fields.filter((field) => field.key);
  /** Without a key, the duplicate rules of the object and of its tables find the record. */
  const byRules = (target ?? writable(step.table))?.parent === null;
  const wrong = (what: string) =>
    error instanceof ApiError && error.field === `steps[${index}].${what}` ? messageOf(error) : null;
  const reason = error instanceof ApiError && wrong("script") ? error.reason : null;
  const script = reason?.reason === "transaction_script" ? reason : null;
  const problem = wrong("script");
  const title = texts.stepOn(rank, nameOf(step.table));

  const before: Readable[] = steps.slice(0, index).map((one, at) => ({
    name: stepName(at),
    about: texts.fromStep(at + 1),
    list: one.script.trimStart().startsWith("["),
    fields: () => [
      { name: "id", about: texts.id },
      ...fieldsOf(schemas, one.table, true)
        .filter((field) => gives(one.script, field.name))
        .map(({ name, about }) => ({ name, about })),
    ],
  }));
  const readable: Readable[] = [
    {
      name: EVENT,
      about: texts.message,
      fields: () => [...message, ...MESSAGE_FIELDS.map((name) => ({ name, about: texts.fromCrm }))],
    },
    ...before,
  ];
  const given: Proposal[] = [
    ...fields.map(({ name, about }) => ({ name, about })),
    { name: "$source", about: texts.from },
    { name: "$where", about: texts.only },
  ];

  return (
    <section className="card stack tight transaction-step" aria-label={title}>
      <div className="row">
        <h3>{title}</h3>
        {!readOnly && (
          <>
            {index > 0 && (
              <Button aria-label={t.arrange.upThis(texts.step(rank))} onClick={() => onMove(index - 1)}>
                {t.arrange.up}
              </Button>
            )}
            <Button aria-label={texts.removeStep(rank)} onClick={onRemove}>
              {t.services.removeOne}
            </Button>
          </>
        )}
      </div>
      <div className="transaction-choices">
        <Select
          label={texts.table}
          value={step.table}
          disabled={readOnly}
          onChange={(table) => {
            // What was written stays: only what the CRM proposed is proposed again.
            const untouched = step.script === restart(step.table);
            onChange({ table, key: [], missing: "keep", ...(untouched && { script: restart(table) }) });
          }}
          options={[
            ...(target ? [] : [{ value: step.table, label: step.table }]),
            ...targets.map(({ table }) => ({ value: table, label: nameOf(table) })),
          ]}
          error={wrong("table") ?? (target?.parent && parent === null ? texts.parentMissing : null)}
        />
        <Select
          label={texts.action}
          help={deletes && inRecord ? texts.removeRowHelp : texts.actionHelp[step.action]}
          value={step.action}
          disabled={readOnly}
          onChange={(action) => onChange({ action: action as TransactionAction })}
          options={ACTIONS.map((value) => ({ value, label: texts.actions[value] }))}
        />
        {step.action !== "add" && (
          <div className="transaction-key">
            {readOnly ? (
              <strong id={keyId}>{texts.key}</strong>
            ) : (
              <Select
                label={texts.key}
                help={byRules ? texts.keyRules : parent === null ? texts.keyHelp : texts.keyInside(parent + 1)}
                value=""
                onChange={(key) => key && onChange({ key: [...step.key, key] })}
                options={[
                  { value: "", label: step.key.length > 0 ? texts.addKey : byRules ? texts.byRules : texts.chooseKey },
                  ...keys
                    .filter(({ name }) => !step.key.includes(name))
                    .map(({ name, about }) => ({ value: name, label: about })),
                ]}
                error={wrong("key")}
              />
            )}
            {readOnly && byRules && step.key.length === 0 && <p>{texts.byRules}</p>}
            {step.key.length > 0 && (
              <ol className="chosen" aria-labelledby={readOnly ? keyId : undefined}>
                {step.key.map((key) => {
                  const known = keys.find(({ name }) => name === key);
                  const shown = known?.about ?? key;
                  return (
                    <li key={key} className={known ? undefined : "to-change"}>
                      {shown}
                      {!known && ` (${texts.keyGone})`}
                      {!readOnly && (
                        <button
                          type="button"
                          aria-label={t.common.removeThis(shown)}
                          onClick={() => onChange({ key: step.key.filter((one) => one !== key) })}
                        >
                          ×
                        </button>
                      )}
                    </li>
                  );
                })}
              </ol>
            )}
          </div>
        )}
        {inRecord && !deletes && (
          <Select
            label={texts.missing}
            help={missing === "delete" ? texts.missingHelp : undefined}
            value={missing}
            disabled={readOnly}
            onChange={(chosen) => onChange({ missing: chosen as TransactionMissing })}
            options={MISSING.map((value) => ({ value, label: texts.missings[value] }))}
            error={wrong("missing")}
          />
        )}
      </div>
      <Code
        // Another one only when it is not someone who writes it.
        key={`${step.id} ${step.table}`}
        label={texts.scriptOf(rank)}
        value={step.script}
        onChange={readOnly ? undefined : (text) => onChange({ script: text })}
        problem={script?.line ? { line: script.line, column: script.column, text: problem! } : null}
        proposals={(text, at) => proposalsFor(text, at, readable, given, checks())}
      />
      {problem && (
        <p role="alert" className="error">
          {texts.step(rank)}
          {t.common.colon}
          {problem}
        </p>
      )}
      {/* In French whatever the language: these are the words of the engine. */}
      {script?.detail && (
        <p className="muted transaction-note" lang="fr">
          {script.detail}
        </p>
      )}
      <p className="muted">
        {[
          parent !== null && texts.givesRows(parent + 1),
          missing === "delete" && texts.onlyIts,
          parent === null && !deletes && texts.gives,
          !readOnly && (deletes ? texts.onlyKey : texts.absent),
          !readOnly && texts.checksHelp,
        ]
          .filter(Boolean)
          .join(" ")}
      </p>
      {!readOnly && (
        <p className="muted">
          <Icon name="pen" size={16} /> {texts.scriptHelp}
        </p>
      )}
    </section>
  );
}

interface Writable {
  name: string;
  about: string;
  /** It can tell a record from the others. */
  key: boolean;
}

/** The fields of a table. `object`: with what the records of every object have. */
function fieldsOf(schemas: ExtendedSchema[], table: string, object: boolean): Writable[] {
  const schema = schemas.find((one) => one.target === table && one.archived_at === null);
  const own = activeFields(schema).map((field) => ({
    name: field.key,
    about: named(field.labels),
    key: isKey(field),
  }));
  const base = writable(table);
  if (base) {
    const columns = base.fields.map((name) => ({
      name,
      about: columnName(table, name) ?? name,
      key: base.keys.includes(name),
    }));
    return [...columns, ...own];
  }
  if (!object) return own;
  return [
    { name: NAME, about: t.common.name, key: true },
    { name: IN_CHARGE, about: columnName("accounts", IN_CHARGE) ?? IN_CHARGE, key: false },
    ...own,
  ];
}
