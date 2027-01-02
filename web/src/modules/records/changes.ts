import type { Labels } from "../../api/types/Labels.ts";
import type { Change } from "../../api/types/Change.ts";
import type { Event } from "../../api/types/Event.ts";
import type { Field } from "../../api/types/Field.ts";
import type { TeamChoice } from "../../api/types/TeamChoice.ts";
import type { WorkflowCall } from "../../api/types/WorkflowCall.ts";
import type { WorkflowFailure } from "../../api/types/WorkflowFailure.ts";
import type { WorkflowPassage } from "../../api/types/WorkflowPassage.ts";
import type { WorkflowRefused } from "../../api/types/WorkflowRefused.ts";
import type { AutomationRun } from "../../api/types/AutomationRun.ts";
import type { WorkflowSender } from "../../api/types/WorkflowSender.ts";
import type { WorkflowTrigger } from "../../api/types/WorkflowTrigger.ts";
import type { WorkflowRecord } from "../../api/types/WorkflowRecord.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { activeOnly, type Values, valueText } from "../schemas/values.ts";
import { toldAction } from "../workflows/actions.ts";
import { placeOf, whyOf } from "../workflows/calls.ts";
import { type AnyRecord, fieldsOf, labelOf, type RecordKind, targetOf, type Words } from "./kind.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { whyText } from "../workflows/refused.ts";
import { named } from "../../i18n/names.ts";
import { capital, enumeration, type Reason } from "../../i18n/words.ts";
import { byText, endText } from "../workflows/automations/runs.ts";
import { unmetText } from "../workflows/words.ts";

export interface Difference {
  key: string;
  label: string;
  /** What changed, ready to be shown. */
  text: string;
}

export function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || !a || !b) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const [left, right] = [a as Record<string, unknown>, b as Record<string, unknown>];
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  return [...keys].every((key) => same(left[key], right[key]));
}

function shortened(text: string): string {
  return text.length > 80 ? `${text.slice(0, 79)}…` : text;
}

/** « before → after ». */
export function arrow(before: string | null, after: string | null): string {
  return `${shortened(before ?? t.records.empty)} → ${shortened(after ?? t.records.empty)}`;
}

function ownDifferences<Key extends string>(
  kind: RecordKind<Key>,
  before: Values,
  after: Values,
  words: Words<Key>,
): Difference[] {
  const text = (key: string, value: JsonValue | undefined) => {
    if (value === undefined || value === null) return null;
    return words.own?.(key as Key, value) ?? String(value);
  };
  return Object.keys(kind.labels)
    .filter((key) => !same(before[key] ?? null, after[key] ?? null))
    .map((key) => {
      const label = labelOf(kind, key as Key, after);
      if (kind.opaque?.includes(key as Key)) return { key, label, text: t.records.fieldChanged };
      return { key, label, text: arrow(text(key, before[key]), text(key, after[key])) };
    });
}

function propertyDifference(
  field: Field | undefined,
  before: JsonValue | undefined,
  after: JsonValue | undefined,
  schemas: ExtendedSchema[],
): Difference {
  if (!field) {
    return { key: "", label: t.records.deletedProperty, text: t.records.fieldChanged };
  }
  const text = (value: JsonValue | undefined) =>
    value === undefined || value === null ? null : valueText(field, value, schemas);
  const [old, current] = [text(before), text(after)];
  return {
    key: `extended.${field.key}`,
    label: named(field.labels),
    // Two lists of the same length.
    text: old === current ? t.records.contentChanged : arrow(old, current),
  };
}

/** What changed between two readings of the same record. */
export function differences<Key extends string>(
  kind: RecordKind<Key>,
  before: AnyRecord,
  after: AnyRecord,
  words: Words<Key>,
): Difference[] {
  const own = (record: AnyRecord) => record as unknown as Values;
  return [
    ...ownDifferences(kind, own(before), own(after), words),
    ...words.fields
      .filter(({ key }) => !same(before.extended[key], after.extended[key]))
      .map((field) =>
        propertyDifference(field, before.extended[field.key], after.extended[field.key], words.schemas),
      ),
    ...(after.specializations ?? []).flatMap(({ key, labels, table, extended }) => {
      const old = before.specializations?.find((one) => one.key === key)?.extended ?? {};
      return fieldsOf(table, words.schemas)
        .filter((field) => !same(old[field.key], extended[field.key]))
        .map((field) => ({
          ...propertyDifference(field, old[field.key], extended[field.key], words.schemas),
          key: `specializations.${key}.${field.key}`,
          label: inSpecialization(labels, named(field.labels)),
        }));
    }),
  ];
}

/** « Panne matérielle, Numéro de série ». */
const inSpecialization = (specialization: Labels, what: string) =>
  `${named(specialization)}, ${what}`;

export interface Line {
  icon: IconName;
  color: Color;
  /** Follows the name of the author. */
  verb: string;
  details: string[];
  /** Records that it tells of. Their names are read apart: not everyone sees them. */
  records?: { target: string; id: string; object: string }[];
}

/** Start of the names of the columns made for properties. */
const PROPERTY = /^x_/;

/** What changed in the columns of the properties. */
function columnDifferences(
  before: Values,
  after: Values,
  words: Pick<Words<never>, "fields" | "schemas">,
): Difference[] {
  const changed = (column: string) => !same(before[column] ?? null, after[column] ?? null);
  const known = words.fields.filter(({ column_name }) => column_name && changed(column_name));
  const names = words.fields.map((field) => field.column_name);
  const deleted = Object.keys({ ...before, ...after }).filter(
    (column) => PROPERTY.test(column) && !names.includes(column) && changed(column),
  );
  return [
    ...known.map((field) => {
      const column = field.column_name!;
      return propertyDifference(field, before[column], after[column], words.schemas);
    }),
    ...deleted.map((column) =>
      propertyDifference(undefined, before[column], after[column], words.schemas),
    ),
  ];
}

export interface ChangedRow {
  id: string;
  before?: Values;
  after?: Values;
}

/** The rows of a table that an event is about, each as it was and as it became. */
export function rowsOf(event: Event, table: string): ChangedRow[] {
  const changes = event.changes.filter((change) => change.table_name === table);
  return [...new Set(changes.map(({ row_id }) => row_id))].map((id) => ({
    id,
    ...rowOf<Values>({ ...event, changes: changes.filter(({ row_id }) => row_id === id) }, table),
  }));
}

/**
 * The same event with only the row that it is about, then the rows that lost or gained what a
 * single one has. `more`: columns of the program that a single row has too.
 */
export function aboutOne(
  event: Event,
  table: string,
  { schemas }: Pick<Words<never>, "schemas">,
  more: string[] = [],
): { event: Event; about: ChangedRow | undefined; others: ChangedRow[] } {
  // Whatever the field asks now: it may have asked for a single one then.
  const fields = fieldsOf(table, schemas).filter(({ type }) => type === "boolean");
  const ticks = new Set([...more, ...fields.map(({ column_name }) => column_name)]);
  const moved = ({ before = {}, after = {} }: ChangedRow) =>
    Object.keys({ ...before, ...after }).filter(
      (column) => !same(before[column] ?? null, after[column] ?? null),
    );
  const follows = (row: ChangedRow) =>
    Boolean(row.before && row.after) && moved(row).every((column) => ticks.has(column));
  const gains = (row: ChangedRow) => moved(row).some((column) => row.after?.[column] === true);
  const rows = rowsOf(event, table);
  const about = rows.find((row) => !follows(row)) ?? rows.find(gains) ?? rows[0];
  const changes = event.changes.filter(
    ({ row_id, table_name }) => table_name !== table || row_id === about?.id,
  );
  return { event: { ...event, changes }, about, others: rows.filter((row) => row !== about) };
}

/** What those others lost or gained. `name`: what people know a row by. */
export function otherChanges(
  others: ChangedRow[],
  table: string,
  { schemas }: Pick<Words<never>, "schemas">,
  name: (row: Values) => string,
): string[] {
  const fields = fieldsOf(table, schemas);
  return others.flatMap(({ before, after }) =>
    before && after
      ? columnDifferences(before, after, { schemas, fields }).map(
          ({ label, text }) => `${name(after)} · ${label}${t.common.colon}${text}`,
        )
      : [],
  );
}

type RowChange = "added" | "changed" | "removed";

/** What changed in the tables that the tenant linked to the record. */
function linkedChanges(event: Event, { linked = [], schemas }: Words<never>) {
  const tables = linked.filter(({ kind }) => kind === "lines");
  return tables.flatMap(({ table, labels }) => {
    const fields = fieldsOf(table, schemas);
    const onlySome = onlySomeChanges(event, table, { linked, schemas });
    const changed = rowsOf(event, table);
    // Only what it has besides what all the others have.
    const alone = onlySome.filter(({ row }) => !changed.some(({ id }) => id === row));
    const ofRows = changed.map(({ id, before, after }) => {
      const what: RowChange = !before ? "added" : after ? "changed" : "removed";
      const row = (after ?? before)!;
      const values = Object.fromEntries(
        fields.map(({ key, column_name }) => [key, column_name ? row[column_name] : undefined]),
      );
      const details =
        before && after
          ? columnDifferences(before, after, { fields, schemas }).map(
              ({ label, text }) => `${label}${t.common.colon}${text}`,
            )
          : [];
      details.push(...onlySome.filter((one) => one.row === id).flatMap((one) => one.details));
      return { what, table: named(labels), row: rowText(fields, values, schemas), details };
    });
    return [
      ...ofRows,
      ...alone.map(({ details }) => {
        const what: RowChange = "changed";
        return { what, table: named(labels), row: details.join(" · "), details: [] as string[] };
      }),
    ];
  });
}

/** What changed in the specializations of the record, or of the rows of a linked table. */
function onlySomeChanges(
  event: Event,
  host: string | null,
  { linked = [], schemas }: Pick<Words<never>, "schemas" | "linked">,
): { row: JsonValue | undefined; details: string[] }[] {
  const all = linked.filter((one) => one.kind === "specialization" && one.host === host);
  return all.flatMap(({ table, labels }) =>
    rowsOf(event, table).map(({ before, after }) => ({
      row: (after ?? before)?.row_id,
      details: columnDifferences(before ?? {}, after ?? {}, {
        fields: fieldsOf(table, schemas),
        schemas,
      }).map(({ label, text }) => `${inSpecialization(labels, label)}${t.common.colon}${text}`),
    })),
  );
}

/** Enough to know which one it is. */
const TOLD = 3;

/** What a row of such a table is known by: its first values. */
export function rowText(fields: Field[], values: Values, schemas: ExtendedSchema[]): string {
  const texts = activeOnly(fields).flatMap((field) => {
    const value = values[field.key];
    if (value === undefined || value === null || field.type === "object") return [];
    return [shortened(valueText(field, value, schemas))];
  });
  return texts.slice(0, TOLD).join(", ") || t.linked.emptyRow;
}

const tableOf = ({ name, made }: RecordKind<string>) => made?.table ?? `${name}.${name}`;

/** What changed in the record itself or in its properties. */
export function changedFields<Key extends string>(
  kind: RecordKind<Key>,
  event: Event,
  words: Words<Key>,
): Difference[] {
  return event.changes.flatMap((change: Change) => {
    if (change.table_name !== tableOf(kind)) return [];
    const before = (change.before ?? {}) as Values;
    const after = (change.after ?? {}) as Values;
    return [
      ...ownDifferences(kind, before, after, words),
      ...columnDifferences(before, after, words),
    ];
  });
}

/** The row of a table an event is about, as it became or as it was. */
export function rowOf<Row>(event: Event, table: string): { before?: Row; after?: Row } {
  const [first, ...others] = event.changes.filter((change) => change.table_name === table);
  // Its own columns, then its properties: only what comes out of it is told.
  const last = others.findLast((change) => change.row_id === first?.row_id) ?? first;
  return {
    before: (first?.before ?? undefined) as Row | undefined,
    after: (last?.after ?? undefined) as Row | undefined,
  };
}

/** What changed in the properties of a row linked to the record, and in what only some rows have, one line each. */
export function addedChanges(
  event: Event,
  table: string,
  words: Pick<Words<never>, "schemas" | "linked">,
): string[] {
  const { before, after } = rowOf<Values>(event, table);
  const theirs = onlySomeChanges(event, table, words).flatMap(({ details }) => details);
  if (!before || !after) return theirs;
  const { schemas } = words;
  const own = columnDifferences(before, after, { schemas, fields: fieldsOf(table, schemas) });
  return [...own.map(({ label, text }) => `${label}${t.common.colon}${text}`), ...theirs];
}

/** What changed in a record and in what only some have, one line each. */
function changeTexts<Key extends string>(
  kind: RecordKind<Key>,
  event: Event,
  words: Words<Key>,
): string[] {
  const own = changedFields(kind, event, words).map(
    ({ label, text }) => `${label}${t.common.colon}${text}`,
  );
  const some = onlySomeChanges(event, null, words as unknown as Words<never>);
  return [...own, ...some.flatMap(({ details }) => details)];
}

/** Without what a merge tells by itself: that the record that was kept changed. */
export function toldOnce(events: Event[]): Event[] {
  const merges = new Set(
    events.filter(({ merged_with }) => merged_with).map(({ operation_id }) => operation_id),
  );
  return events.filter(
    ({ kind, operation_id }) => !(kind.endsWith(".updated") && merges.has(operation_id)),
  );
}

/** An event all types of record have, in plain words. */
export function describeCommon<Key extends string>(
  kind: RecordKind<Key>,
  event: Event,
  words: Words<Key>,
): Line {
  switch (event.kind) {
    case `${kind.one}.created`:
      return { icon: "plus", color: "blue", verb: t.records.created, details: [] };
    case `${kind.one}.archived`:
      return { icon: "box", color: "orange", verb: t.records.archived, details: [] };
    case `${kind.one}.restored`:
      return { icon: "undo", color: "green", verb: t.records.restored, details: [] };
    case `${kind.one}.anonymised`:
      return { icon: "lock", color: "orange", verb: t.records.anonymised, details: [] };
    case `${kind.one}.kept`:
      return { icon: "check", color: "green", verb: t.records.kept, details: [] };
    case `${kind.one}.updated`: {
      const details = changeTexts(kind, event, words);
      const rows = linkedChanges(event, words as unknown as Words<never>);
      const [only] = rows;
      if (only && rows.length === 1 && details.length === 0) {
        return {
          icon: "tree",
          color: "teal",
          verb: t.linked.did[only.what](only.table),
          details: [only.row, ...only.details],
        };
      }
      details.push(
        ...rows.map(({ what, table, row }) => t.linked.told[what](table) + t.common.colon + row),
      );
      return { icon: "pen", color: "purple", verb: t.records.updated, details };
    }
    case `${kind.one}.merged`:
      return {
        icon: "box",
        color: "purple",
        verb: t.merging.told,
        details: changeTexts(kind, event, words),
        ...(event.merged_with && {
          records: [{ target: targetOf(kind), id: event.merged_with, object: t.merging.other }],
        }),
      };
    case "workflow_instance.advanced": {
      const line = passageLine(event, words.member);
      // The button asked for them: this is a single thing for whoever pressed it.
      if (line) return { ...line, details: [...changeTexts(kind, event, words), ...line.details] };
      return { icon: "pen", color: "purple", verb: t.records.otherChange, details: [] };
    }
    default:
      // The company made it, and it was sent from this record.
      if (event.labels) {
        const verb = t.events.sentFrom(named(event.labels));
        return { icon: "bolt", color: "orange", verb, details: [] };
      }
      return (
        passageLine(event, words.member) ?? {
          icon: "pen",
          color: "purple",
          verb: t.records.otherChange,
          details: [],
        }
      );
  }
}

const madeRecords = (made: WorkflowRecord[], tell = (object: string, _found: boolean) => object) =>
  made.flatMap(({ target, id, labels, found, archived_duplicate: twin }) =>
    target
      ? [
          { target, id, object: tell(capital(named(labels)), found ?? false) },
          ...(twin ? [{ target, id: twin, object: t.duplicates.twin }] : []),
        ]
      : [],
  );

/** What was empty in the records that were there already, and is not any more. */
export const filledTexts = (made: WorkflowRecord[]) =>
  made.flatMap(({ labels, filled = [] }) =>
    filled.length > 0
      ? [t.workflows.told.filled(capital(named(labels)), enumeration(filled.map(named)))]
      : [],
  );

/** Who received it among those of a team, and why, or why nobody did. */
export const chosenTexts = (chosen: TeamChoice[], member: (id: string) => string = () => "…") =>
  chosen.map(({ field, team, way, person, by_default, count, guard, passed_over: passed }) => {
    const { told, gone } = t.workflows.team;
    const [what, where] = [named(field), team ?? gone];
    if (!person) {
      const why = passed
        ? (["away", "full", "barred"] as const).flatMap((one) => (passed[one] ? [told.passed[one](passed[one])] : []))
        : [];
      return told.nobody(what, where, why.join(", "));
    }
    const name = member(person);
    if (by_default) return told.byDefault(what, name, where);
    return way === "turn"
      ? told.turn(what, name, where)
      : told.least(what, name, where, count ?? 0, guard ? named(guard) : null);
  });

/** What a workflow could not do for a record. */
function failureLine(event: Event): Line | null {
  type Failure = Pick<WorkflowFailure, "labels" | "instance_id" | "by" | "reason">;
  const failure = rowOf<Failure>(event, "workflows.failures").after;
  if (!failure) return null;
  const { told } = t.workflows;
  const workflow = named(failure.labels);
  return {
    icon: "tree",
    color: "orange",
    verb:
      failure.by.kind === "timed"
        ? told.notActed(toldAction(failure.by.action), workflow)
        : failure.instance_id
          ? told.notAdvanced(workflow)
          : told.notStarted(workflow),
    details: [textOf(failure.reason as unknown as Reason) ?? t.failures.invalid],
  };
}

/** How the call of an outside service by a workflow went. */
function callLine(event: Event): Line | null {
  type Call = Pick<WorkflowCall, "labels" | "step" | "moment" | "service" | "reason"> & {
    example: boolean;
  };
  const call = rowOf<Call>(event, "workflows.calls").after;
  if (!call) return null;
  const { calls } = t.workflows;
  const service = named(call.service);
  return event.kind === "workflow_call.done"
    ? {
        icon: "bolt",
        color: "green",
        verb: calls.did(service),
        details: [placeOf(call), ...(call.example ? [calls.example] : [])],
      }
    : {
        icon: "bolt",
        color: "orange",
        verb: calls.didNot(service),
        details: [whyOf(call.reason), placeOf(call)],
      };
}

/** What sent an event: a workflow at one of its steps, or an automation. */
const senderText = ({ workflow, to }: WorkflowSender) =>
  to
    ? t.workflows.told.sentBy(named(workflow), named(to))
    : t.automations.told.sentBy(named(workflow));

/** The start of an automation and its end: the page of the record tells all the rest. */
function runLine(event: Event): Line | null {
  type Run = Pick<AutomationRun, "labels" | "by" | "outcome" | "reason">;
  const run = rowOf<Run>(event, "workflows.runs").after;
  if (!run) return null;
  const { told } = t.automations;
  const name = named(run.labels);
  const why = endText(run);
  const details = why ? [why] : [];
  switch (event.kind) {
    case "automation_run.started":
      return { icon: "tree", color: "teal", verb: told.started(name), details: [byText(run.by)] };
    case "automation_run.ended":
      return { icon: "tree", color: "green", verb: told.ended(name), details };
    case "automation_run.failed":
      return { icon: "tree", color: "orange", verb: told.failed(name), details };
    case "automation_run.stopped":
      return { icon: "tree", color: "orange", verb: told.stopped(name), details };
    case "automation_run.record_made":
      return { icon: "tree", color: "teal", verb: told.made(name), details: [] };
    case "automation_run.record_found":
      return { icon: "tree", color: "teal", verb: told.found(name), details: [] };
    default:
      return null;
  }
}

function refusedVerb(kind: string, name: string): string {
  if (kind === "workflow_refusal.stayed") return t.workflows.told.stayed(name);
  return (kind === "workflow_refusal.automation" ? t.automations : t.workflows).told.notStarted(name);
}

/** Why an event that was sent from a record had nothing start, or advance. */
function refusalLine(event: Event): Line | null {
  type Refusal = { labels: Labels; by: WorkflowTrigger; why: WorkflowRefused };
  const refusal = rowOf<Refusal>(event, "workflows.refusals").after;
  if (!refusal) return null;
  const { by } = refusal;
  return {
    icon: "tree",
    color: "orange",
    verb: refusedVerb(event.kind, named(refusal.labels)),
    details: [
      whyText(refusal.why),
      ...(by.kind === "event"
        ? [t.workflows.told.event(t.workflows.eventOf(named(by.object), named(by.labels)))]
        : []),
    ],
  };
}

/** Where a record goes in a workflow, and why. */
function passageLine(event: Event, member?: (id: string) => string): Line | null {
  if (event.kind === "workflow_failure.created") return failureLine(event);
  if (event.kind.startsWith("automation_run.")) return runLine(event);
  if (event.kind.startsWith("workflow_refusal.")) return refusalLine(event);
  if (event.kind.startsWith("workflow_call.")) return callLine(event);
  const passage = rowOf<{ last: WorkflowPassage }>(event, "workflows.instances").after?.last;
  if (!passage) return null;
  const { told } = t.workflows;
  const { by } = passage;
  const [workflow, to] = [named(passage.workflow), named(passage.to)];
  const why =
    by.kind === "button"
      ? told.button(named(by.labels))
      : by.kind === "records"
        ? told.records(named(by.object))
        : by.kind === "event"
          ? (by.record ? told.because : told.event)(
              t.workflows.eventOf(named(by.object), named(by.labels)),
            )
          : by.kind === "expired"
            ? t.workflows.expiration.told(by.after.amount ?? 0, by.after.unit)
            : by.kind === "timed"
              ? t.workflows.timed.told(by.after.amount ?? 0, by.after.unit, to)
              : by.kind === "late"
              ? t.workflows.normal.told(by.after.amount ?? 0, by.after.unit)
              : by.kind === "launch"
              ? byText(by)
              : by.kind === "merge"
                ? t.merging.stoppedBy
                : told.reason(by.reason);
  // Another workflow sent it, or this one did.
  const from = by.kind === "event" && by.from ? [senderText(by.from)] : [];
  const sent = (passage.sent_events ?? []).map(({ labels }) => told.sent(named(labels)));
  const guard = passage.guard ? [told.guard(named(passage.guard))] : [];
  // What the step that it left had still to do.
  const dropped = passage.dropped ? [told.dropped(passage.dropped)] : [];
  const kept = (passage.kept ?? []).map((field) => told.kept(named(field)));
  const filled = filledTexts(passage.made ?? []);
  const computed = (passage.computed ?? []).map(({ service, version }) => told.computed(named(service), version));
  const chosen = chosenTexts(passage.chosen ?? [], member);
  const reasons = [why, ...guard, ...from, ...sent, ...computed, ...filled, ...chosen, ...kept, ...dropped];
  const isAdded = event.kind === "workflow_instance.record_added";
  const look: Pick<Line, "icon" | "color" | "records"> = {
    icon: "tree",
    color: "blue",
    records: [
      // The one that the event comes from, when it led to this one.
      ...madeRecords(by.kind === "event" && by.record ? [by.record] : []),
      ...madeRecords(passage.made ?? [], isAdded ? undefined : told.madeOne),
    ],
  };
  switch (event.kind) {
    case "workflow_instance.started":
      return { ...look, verb: told.started(workflow, to), details: reasons };
    case "workflow_instance.advanced": {
      const before = passage.from ? named(passage.from) : "";
      return { ...look, verb: told.advanced(workflow, before, to), details: reasons };
    }
    case "workflow_instance.forced": {
      if (by.kind !== "force") return null;
      const before = passage.from ? named(passage.from) : "";
      const details = [
        why,
        ...(by.button ? [told.button(named(by.button))] : []),
        told.unmet(unmetText(by.unmet)),
        ...sent,
        ...filled,
        ...chosen,
        ...dropped,
      ];
      return { ...look, color: "orange", verb: told.forced(workflow, before, to), details };
    }
    case "workflow_instance.moved": {
      if (by.kind !== "move") return null;
      const before = passage.from ? named(passage.from) : "";
      return {
        ...look,
        verb: told.moved(workflow, by.from_version, by.to_version),
        details: [by.same_step ? told.sameStep(to) : told.otherStep(before, to), why, ...dropped],
      };
    }
    case "workflow_instance.stopped":
      return { ...look, color: "orange", verb: told.stopped(workflow, to), details: reasons };
    case "workflow_instance.overdue":
      return { ...look, color: "orange", verb: told.overdue(workflow, to), details: [why] };
    case "workflow_instance.acted":
      if (by.kind !== "timed") return null;
      return { ...look, verb: told.acted(toldAction(by.action), workflow), details: reasons };
    case "workflow_instance.action_passed_over":
      if (by.kind !== "timed") return null;
      return {
        ...look,
        verb: told.passedOver(toldAction(by.action), workflow),
        details: [why, ...(passage.guard ? [told.unmet(named(passage.guard))] : [])],
      };
    case "workflow_instance.records_made":
      // Told by the records themselves: the others that it made have their own history.
      return { icon: "tree", color: "blue", verb: told.made(workflow, to), details: [] };
    case "workflow_instance.records_found":
      return { icon: "tree", color: "blue", verb: told.found(workflow, to), details: [] };
    case "workflow_instance.record_added":
      return { ...look, verb: told.added(workflow), details: [] };
    case "workflow_instance.start_refused":
      return { ...look, verb: told.refused(workflow), details: [told.already(to), why, ...from] };
    default:
      return null;
  }
}

/** Who did it: a person, maybe through a program that works for them, or another program. */
export function authorOf(event: Pick<Event, "actor" | "actor_name" | "connection">): string {
  const name = actorName(event.actor, event.actor_name);
  return event.connection ? t.records.through(name, event.connection) : name;
}

/** Who did what the system reacted to, if it did it. */
export function originOf(event: Pick<Event, "origin" | "origin_name">): string | null {
  return event.origin && actorName(event.origin, event.origin_name);
}

export function actorName(actor: string, name: string | null): string {
  if (name) return name;
  if (actor.startsWith("token:")) return actor.slice("token:".length);
  // Another program, that sends to a webhook service.
  if (actor.startsWith("sender:")) return actor.slice("sender:".length);
  if (actor === "migration") return t.records.byUpdate;
  if (actor === "system" || actor.startsWith("system:")) return t.records.bySystem;
  return t.records.bySupport;
}
