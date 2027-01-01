/**
 * What only some records of an object have, in a form: each part comes and goes with what is
 * typed, before anything is saved.
 */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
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
import { useSettled } from "../../ui/useSettled.ts";
import { completed } from "../presets/start.ts";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import { useLinkedTables } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, type DraftObject, type Values, valuesOf } from "../schemas/values.ts";
import { type SpecializationDrafts, type SpecializationOf, specializationsOf } from "./form.ts";
import { fieldsOf, type RecordKind, targetOf } from "./kind.ts";

type Kind = RecordKind<string>;

const NONE: LinkedTable[] = [];

/** Those of a type of record, the oldest first. */
const specializationsIn = (tables: LinkedTable[], kind: Kind) =>
  tables.filter((one) => one.kind === "specialization" && one.object === targetOf(kind));

interface Known extends SpecializationOf {
  labels: Labels;
  /** Archived ones included. */
  fields: Field[];
}

interface Options {
  kind: Kind;
  schemas: ExtendedSchema[];
  /** The record as it would be sent, with its id if it is saved already. */
  record: object;
  drafts: SpecializationDrafts;
  onChange: (drafts: SpecializationDrafts) => void;
  /** What the record has there. */
  saved?: Specialization[] | undefined;
}

export function useSpecializations({
  kind,
  schemas,
  record,
  drafts,
  onChange,
  saved = [],
}: Options) {
  const { tenant, api } = useTenant();
  const target = targetOf(kind);
  const { data = NONE } = useLinkedTables();
  const tables = specializationsIn(data, kind);
  const guarded = tables.some(({ guard }) => guard !== null);
  const ask = (record: string) => {
    const body: SpecializationsAsked = { record: JSON.parse(record) };
    return api<string[]>("POST", `/schemas/specializations/${target}/active`, body);
  };
  const typed = JSON.stringify(record);
  const settled = useSettled(typed);
  const met = useQuery({
    queryKey: [tenant.id, "specializations", target, settled],
    queryFn: () => ask(settled),
    enabled: guarded,
    // What is on the screen stays there until the answer comes.
    placeholderData: keepPreviousData,
    gcTime: 0,
  });
  const meets = (keys: string[] | undefined) => (one: LinkedTable) =>
    one.guard === null ||
    (keys ? keys.includes(one.key) : saved.some(({ key, active }) => active && key === one.key));
  const isActive = meets(met.data);
  const all: Known[] = tables.map(({ key, table, labels }) => ({
    key,
    table,
    labels,
    fields: fieldsOf(table, schemas),
  }));
  const parts = all.flatMap((one, index): { key: string; part: (error: unknown) => ReactNode }[] => {
    const { key, labels, fields } = one;
    if (isActive(tables[index]!)) {
      if (activeOnly(fields).length === 0) return [];
      const part = (error: unknown) => (
        <>
          <h2>{named(labels)}</h2>
          <ExtendedInput
            fields={fields}
            drafts={drafts[key] ?? {}}
            onChange={(typed) => onChange({ ...drafts, [key]: typed })}
            schemas={schemas}
            error={error}
            path={`specializations.${key}`}
          />
        </>
      );
      return [{ key, part }];
    }
    const values = saved.find((one) => one.key === key)?.extended ?? {};
    if (Object.keys(values).length === 0) return [];
    const part = () => (
      <NoLonger labels={labels}>
        <ExtendedValues fields={fields} values={values} schemas={schemas} />
      </NoLonger>
    );
    return [{ key, part }];
  });
  return {
    all,
    /** Those that the record would have, as far as is known now. */
    active: all.filter((_, index) => isActive(tables[index]!)),
    /** Each one that has something to show. */
    parts,
    /** Why the server could not tell which ones. */
    error: met.error,
    /** The record to send with what was typed in those that it has: the screen may be late. */
    sent: async <Input extends object>(input: Input) => {
      const keys = guarded ? await ask(typed) : [];
      const active = tables.filter(meets(keys));
      return { ...input, specializations: specializationsOf(active, drafts, schemas) };
    },
  };
}

/** The same for a record to come, which starts with nothing there. */
export function useNewSpecializations(options: Pick<Options, "kind" | "schemas" | "record">) {
  const { schemas } = options;
  const [drafts, setDrafts] = useState<SpecializationDrafts>({});
  const its = useSpecializations({ ...options, drafts, onChange: setDrafts });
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

/** What the record had there, and keeps, although it no longer applies. */
export const NoLonger = ({
  labels,
  title = named(labels),
  children,
}: {
  labels: Labels;
  title?: string;
  children: ReactNode;
}) => (
  <div className="stack no-longer">
    <h2>
      {title} · <span className="muted">{t.linked.noLonger}</span>
    </h2>
    {children}
  </div>
);
