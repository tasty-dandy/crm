/**
 * What only some records of an object have, in a form: each part comes and goes with what is
 * typed, before anything is saved.
 */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Fragment, type ReactNode, useState } from "react";
import type { Labels } from "../../api/types/Labels.ts";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { RecordCopy } from "../../api/types/RecordCopy.ts";
import type { Specialization } from "../../api/types/Specialization.ts";
import type { Field } from "../../api/types/Field.ts";
import type { SpecializationsAsked } from "../../api/types/SpecializationsAsked.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import { list } from "../../ui/format.ts";
import { useSettled } from "../../ui/useSettled.ts";
import { completed } from "../presets/start.ts";
import { ExtendedInput, SavedRow } from "../schemas/ExtendedInput.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import { Live } from "../schemas/formula/Live.tsx";
import { MaskedRow } from "../schemas/Masked.tsx";
import { useLinkedTables } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, type DraftObject, type Values, valuesOf } from "../schemas/values.ts";
import { AddedLines } from "./Added.tsx";
import { draftsIn, type SpecializationDrafts, type SpecializationOf, specializationsOf } from "./form.ts";
import { fieldsOf, type RecordKind, targetOf, writeOf } from "./kind.ts";

type Kind = RecordKind<string>;

const NONE: LinkedTable[] = [];

/** Those of a type of record, or of the rows of a linked table, the oldest first. */
const specializationsIn = (tables: LinkedTable[], target: string) =>
  tables.filter(
    (one) => one.kind === "specialization" && one.can_read && (one.host ?? one.object) === target,
  );

/** Whether the person can change what a record has there. */
function useWritable() {
  const { can } = useTenant();
  return ({ own_rights, can_write, object }: LinkedTable) =>
    own_rights ? can_write : can(writeOf({ name: object.replace(".", ":") }));
}

/** What is not in any specialization: shown as it is to who can only change one of them. */
export function OfRecord({ kind, children }: { kind: Pick<Kind, "name">; children: ReactNode }) {
  const { can } = useTenant();
  if (can(writeOf(kind))) return children;
  return (
    <fieldset disabled>
      <p className="muted">{t.linked.readOnly}</p>
      {children}
    </fieldset>
  );
}

/** Whether what is typed has it, once the server told which ones it would have. */
const isMet = (keys: string[], { guard, key }: LinkedTable) => guard === null || keys.includes(key);

/** Asks which ones a record would have. `typed`: as the API has it. */
function useAsk() {
  const { api } = useTenant();
  return (target: string, typed: object) => {
    const body: SpecializationsAsked = { record: typed as SpecializationsAsked["record"] };
    return api<string[]>("POST", `/schemas/specializations/${target}/active`, body);
  };
}

/** What to send of those of a record or of a row: the screen may be late. */
export function useSent() {
  const ask = useAsk();
  const isWritable = useWritable();
  const { data = NONE } = useLinkedTables();
  return async (
    target: string,
    typed: object,
    drafts: SpecializationDrafts,
    schemas: ExtendedSchema[],
  ) => {
    const tables = specializationsIn(data, target).filter(isWritable);
    const keys = tables.some(({ guard }) => guard !== null) ? await ask(target, typed) : [];
    return specializationsOf(tables.filter((one) => isMet(keys, one)), drafts, schemas);
  };
}

interface Known extends SpecializationOf {
  labels: Labels;
  /** Archived ones included. */
  fields: Field[];
}

interface Options {
  /** Name in the schemas of the type of record, or of the linked table. */
  target: string;
  schemas: ExtendedSchema[];
  /**
   * The record as it would be sent, with its id if it is saved already. A row also has the id
   * of its record, or this one as `record` while it is being typed.
   */
  record: object;
  drafts: SpecializationDrafts;
  onChange: (drafts: SpecializationDrafts) => void;
  /** What the record has there. */
  saved?: Specialization[] | undefined;
  /** In a row, under its own fields. */
  inRow?: boolean;
  /** Of those that it has, the fields to ask for: all of them if it is not told. */
  isAsked?: (key: string, field: Field) => boolean;
  /** Where it is, among what is sent. */
  at?: string;
}

const all = () => true;

export function useSpecializations({
  target,
  schemas,
  record,
  drafts,
  onChange,
  saved = [],
  inRow = false,
  isAsked = all,
  at = "",
}: Options) {
  const { tenant } = useTenant();
  const ask = useAsk();
  const sent = useSent();
  const isWritable = useWritable();
  const { data = NONE } = useLinkedTables();
  const tables = specializationsIn(data, target);
  const guarded = tables.some(({ guard }) => guard !== null);
  const typed = JSON.stringify(record);
  const settled = useSettled(typed);
  const met = useQuery({
    queryKey: [tenant.id, "specializations", target, settled],
    queryFn: () => ask(target, JSON.parse(settled) as object),
    enabled: guarded,
    // What is on the screen stays there until the answer comes.
    placeholderData: keepPreviousData,
    gcTime: 0,
  });
  const known = met.data ?? saved.filter(({ active }) => active).map(({ key }) => key);
  const isActive = (one: LinkedTable) => isMet(known, one);
  const Heading = inRow ? "h3" : "h2";
  const every: Known[] = tables.map(({ key, table, labels }) => ({
    key,
    table,
    labels,
    fields: fieldsOf(table, schemas),
  }));
  const parts = every.flatMap((one, index): { key: string; part: (error: unknown) => ReactNode }[] => {
    const { key, labels, fields } = one;
    const writes = isWritable(tables[index]!);
    const active = isActive(tables[index]!);
    if (active && writes) {
      const asked = activeOnly(fields).filter((field) => isAsked(key, field));
      if (asked.length === 0) return [];
      const there = saved.find((one) => one.key === key)?.extended ?? {};
      const part = (error: unknown) => (
        <SavedRow value={there}>
          <Heading>{named(labels)}</Heading>
          <Live
            target={one.table}
            fields={asked}
            record={{ extended: valuesOf(asked, drafts[key] ?? {}, schemas) }}
            of={(record as { id?: string }).id}
          >
            <ExtendedInput
              fields={asked}
              drafts={drafts[key] ?? {}}
              onChange={(typed) => onChange({ ...drafts, [key]: typed })}
              schemas={schemas}
              error={error}
              path={`${at}specializations.${key}`}
            />
          </Live>
        </SavedRow>
      );
      return [{ key, part }];
    }
    const values = saved.find((one) => one.key === key)?.extended ?? {};
    if (Object.keys(values).length === 0) return [];
    const part = () => (
      <NoLonger labels={labels} inRow={inRow} {...(active && { why: t.linked.readOnly })}>
        <ExtendedValues fields={fields} values={values} schemas={schemas} />
      </NoLonger>
    );
    return [{ key, part }];
  });
  const given = () => sent(target, record, drafts, schemas);
  return {
    all: every,
    /** Those that the record would have, as far as is known now. */
    active: every.filter((_, index) => isActive(tables[index]!) && isWritable(tables[index]!)),
    /** Each one that has something to show. */
    parts,
    /** Why the server could not tell which ones. */
    error: met.error,
    /** What to send of what was typed in those that it has. */
    given,
    /** The record to send with it. */
    sent: async <Input extends object>(input: Input) => ({ ...input, specializations: await given() }),
  };
}

/** The same for a record to come, which starts with nothing there. */
export function useNewSpecializations({
  kind,
  ...options
}: Pick<Options, "schemas" | "record"> & { kind: Kind }) {
  const { schemas } = options;
  const [drafts, setDrafts] = useState<SpecializationDrafts>({});
  const target = targetOf(kind);
  const its = useSpecializations({ ...options, target, drafts, onChange: setDrafts });
  const isTyped = ({ key, fields }: Known) =>
    Object.keys(valuesOf(activeOnly(fields), drafts[key] ?? {}, schemas)).length > 0;
  return {
    ...its,
    /** Whether something would be lost. */
    typed: its.all.some(isTyped),
    /** What is not typed yet, as another record has it. */
    complete: ({ specializations }: RecordCopy) =>
      setDrafts((now) => ({
        ...now,
        ...Object.fromEntries(
          its.all.map(({ key, fields }): [string, DraftObject] => {
            const from = { fields: {}, extended: (specializations[key] ?? {}) as Values };
            const typed = { fields: {}, extended: now[key] ?? {} };
            return [key, completed(typed, from, activeOnly(fields), schemas).extended];
          }),
        ),
      })),
  };
}

/** In the form of a record to come, after its own fields. */
export function SpecializationParts({
  of: { parts, error },
  refused,
}: {
  of: Pick<ReturnType<typeof useSpecializations>, "parts" | "error">;
  /** Answer of the server to the record itself. */
  refused: unknown;
}) {
  return (
    <>
      {parts.map(({ key, part }) => (
        <section key={key} className="stack">
          {part(refused)}
        </section>
      ))}
      <ErrorNote error={error} />
    </>
  );
}

/** What the record had there, and keeps, although it no longer applies, or for another reason. */
export const NoLonger = ({
  labels,
  title = named(labels),
  why = t.linked.noLonger,
  inRow = false,
  children,
}: {
  labels: Labels;
  title?: string;
  why?: string;
  inRow?: boolean;
  children: ReactNode;
}) => {
  const Heading = inRow ? "h3" : "h2";
  return (
    <div className="stack no-longer">
      <Heading>
        {title} · <span className="muted">{why}</span>
      </Heading>
      {children}
    </div>
  );
};

/** The same as `useSpecializations` for a row, in its own form. */
export function useRowSpecializations({
  saved = [],
  ...options
}: Pick<Options, "target" | "schemas" | "record" | "saved" | "isAsked" | "at">) {
  const [drafts, setDrafts] = useState(() => draftsIn(saved, options.schemas));
  return useSpecializations({ ...options, saved, drafts, onChange: setDrafts, inRow: true });
}

/** In the form of a row, after its other fields. */
export const RowSpecializationParts = ({
  of: { parts, error },
  refused,
}: {
  of: Pick<ReturnType<typeof useSpecializations>, "parts" | "error">;
  refused: unknown;
}) => (
  // What waits for another row, or is masked there, is not about this one.
  <MaskedRow value={null}>
    {parts.map(({ key, part }) => (
      <section key={key} className="added stack tight">
        {part(refused)}
      </section>
    ))}
    <ErrorNote error={error} />
  </MaskedRow>
);

/** What a record lacks there: whoever made it could not fill it in. */
export function ToComplete({
  of: { labels, missing },
  fields,
}: {
  of: Pick<Specialization, "labels" | "missing">;
  fields: Field[];
}) {
  const names = fields.filter(({ key }) => missing.includes(key)).map((field) => named(field.labels));
  if (names.length === 0) return null;
  return (
    <p className="banner warm">
      {t.linked.toComplete(named(labels), list(names.map(t.records.quoted)), names.length)}
    </p>
  );
}

/** Under a row: what it has there, and what it keeps although it no longer applies. */
export const SpecializedLines = ({
  all,
  schemas,
}: {
  all: Specialization[];
  schemas: ExtendedSchema[];
}) =>
  all
    .filter(
      ({ active, extended, row, missing }) =>
        Object.keys(extended).length > 0 || (active && (row || missing.length > 0)),
    )
    .map(({ key, table, labels, active, row, extended, missing }) => {
      const lines = (
        <>
          <AddedLines target={table} values={extended} schemas={schemas} row={row} />
          <ToComplete of={{ labels, missing }} fields={fieldsOf(table, schemas)} />
        </>
      );
      if (active) return <Fragment key={key}>{lines}</Fragment>;
      return (
        <span key={key} className="lines no-longer">
          <span className="muted">
            {named(labels)} · {t.linked.noLonger}
          </span>
          {lines}
        </span>
      );
    });
