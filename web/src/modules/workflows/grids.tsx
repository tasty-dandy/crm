/** On the right of a workflow: a step, or something that can happen there and where it leads. */
import type { TenantAccess } from "../../api/types/TenantAccess.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowSingle } from "../../api/types/WorkflowSingle.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import { languagesOf } from "../../core/languages.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { capital, languageName } from "../../i18n/words.ts";
import type { Group, Property, Value } from "../../property-grid/index.ts";
import { type Known as Values, isMeasured, typeOf } from "../guards/definition.ts";
import type { WorkflowBound } from "../../api/types/WorkflowBound.ts";
import type { WorkflowQuantity } from "../../api/types/WorkflowQuantity.ts";
import { Button } from "../../ui/controls.tsx";
import { type GuardSource, guardProperty } from "../guards/guardProperty.tsx";
import { nameValues, renamed, translations } from "../schemas/objects/Grid.tsx";
import { CREATE, FILL, FOLLOWED, isOutside, objectText, SEND, START, WAIT } from "./actions.ts";
import type { Startable } from "./automations/starting.ts";
import { canChange, changeParts } from "./change.ts";
import {
  canDoNothing,
  canMove,
  changedCase,
  type DraftAction,
  type DraftCase,
  type DraftEvent,
  type DraftRecords,
  type DraftStep,
  eventLike,
  expires,
  inTime,
  isOtherwise,
  isPlain,
  movedCase,
  newRecords,
} from "./draft.ts";
import { arrivingSubjects, firstAim, isOwn, sourceOf, targetOf } from "./origins.ts";
import { Origins } from "./Origins.tsx";
import type { Sendable } from "./sending.ts";
import { afterText, caseText, eventChoices, guardText, happensText, type Known } from "./words.ts";

/** What a grid is made of, and what a change of it gives. */
export interface Part<Subject> {
  groups: Group[];
  properties: Property[];
  values: Record<string, Value>;
  /** `null` when the property is not one of these. */
  changed: (key: string, value: Value) => Partial<Subject> | null;
}

/** A text in each language of the company: the main one, then its translations. */
export function textProperties(
  tenant: TenantAccess,
  readOnly: boolean,
  prefix: string,
  label: string,
  help?: string,
): Property[] {
  return languagesOf(tenant).map((language, place) => ({
    key: prefix + language,
    label: place === 0 ? label : capital(languageName(language)),
    group: place === 0 ? "general" : "translations",
    type: "text",
    required: place === 0,
    readOnly,
    ...(place === 0 && help && !readOnly && { help }),
  }));
}

export function stepPart({
  tenant,
  step,
  first,
  at,
  information,
  about,
  known,
  nameOf,
  steps,
  readOnly,
  textOf,
  openEvent,
  openAction,
}: {
  tenant: TenantAccess;
  step: DraftStep;
  /** It is where the workflow starts. */
  first: boolean;
  /** Where it is, in the words of the server. */
  at: string;
  /** What the type of record has. */
  information: WidgetInformation[];
  /** Name of this type. */
  about: string;
  known: Known;
  nameOf: (step: number | null) => string;
  /** Where it can lead. */
  steps: { id: number; name: string }[];
  readOnly: boolean;
  textOf: (action: DraftAction) => string;
  openEvent: (event: number) => void;
  /** `null`: another one. */
  openAction: (moment: WorkflowMoment, action: number | null) => void;
}): Part<DraftStep> {
  const texts = t.workflows;
  const fields = information.filter(
    ({ key, archived }) =>
      key.startsWith("extended.") && (!archived || step.fields.includes(key)),
  );
  const names = `${at}.labels.`;
  const FIELD = "field ";
  const ADD = "+";
  const done = (moment: WorkflowMoment): Group => {
    const actions = inTime(step.actions[moment]);
    const helps = [
      ...(actions.length === 0 ? [texts.noAction] : []),
      ...(moment === "during" ? [texts.timed.dropped] : []),
    ];
    const guardOf = ({ guard }: DraftAction) => {
      if (guard === null) return {};
      return { detail: moment === "during" ? texts.timed.onlyIf(guardText(known, guard)) : texts.conditional };
    };
    return {
      key: moment,
      label: texts.moments[moment],
      ...(helps.length > 0 && !readOnly && { help: helps.join(" ") }),
      rows: {
        items: [
          ...actions.map((action, rank) => ({
            key: String(action.id),
            label:
              moment === "during"
                ? texts.timed.line(afterText(action), textOf(action))
                : `${rank + 1}. ${textOf(action)}`,
            ...guardOf(action),
          })),
          ...(readOnly ? [] : [{ key: ADD, label: `+ ${texts.addAction}` }]),
        ],
        empty: texts.noAction,
        onOpen: (key) => openAction(moment, key === ADD ? null : Number(key)),
      },
    };
  };
  // Nothing leaves the last step.
  const leaves = step.events.length > 0 || expires(step);
  const has = (moment: WorkflowMoment) => leaves || step.actions[moment].length > 0;
  const { expiration } = step;
  const time = `${at}.expiration`;
  const { normal } = step;
  const limit = `${at}.normal`;
  const inNormal = { group: "normal", readOnly } as const;
  const inExpiration = { group: "expiration", readOnly } as const;
  return {
    groups: [
      { key: "general", label: t.objects.general },
      ...translations(tenant),
      {
        key: "fields",
        label: texts.itsFields,
        help: fields.length > 0 ? texts.itsFieldsHelp : texts.noFields,
      },
      done("enter"),
      ...(has("during") ? [done("during")] : []),
      ...(has("exit") ? [done("exit")] : []),
      {
        key: "events",
        label: texts.canHappen,
        rows: {
          items: step.events.map((event) => ({
            key: String(event.id),
            label: happensText(known, event),
            detail:
              event.cases
                .map((one) => `${caseText(known, event, one)} ${texts.cases.leadsTo(nameOf(one.to))}`)
                .join(" · ") || texts.toChoose,
          })),
          empty: expires(step) ? texts.expiration.only : texts.isEnd,
          onOpen: (key) => openEvent(Number(key)),
        },
      },
      // Nothing is late where nothing more happens.
      ...(leaves || normal.amount !== null ? [{ key: "normal", label: texts.normal.title }] : []),
      {
        key: "expiration",
        label: texts.expiration.title,
      },
    ],
    properties: [
      ...textProperties(
        tenant,
        readOnly,
        names,
        t.common.name,
        first ? texts.firstStays : undefined,
      ),
      {
        key: `${at}.key`,
        label: t.objects.key,
        group: "general",
        type: "text",
        code: true,
        readOnly: true,
      },
      { key: "about", label: texts.about, group: "general", type: "text", readOnly: true },
      ...fields.map(
        ({ key, labels }): Property => ({
          key: FIELD + key,
          label: named(labels),
          group: "fields",
          type: "check",
          disabled: readOnly,
        }),
      ),
      ...(leaves || normal.amount !== null
        ? ([
            {
              ...inNormal,
              key: `${limit}.amount`,
              label: texts.normal.after,
              type: "number",
              ...(!readOnly && { help: texts.normal.help }),
            },
          ] satisfies Property[])
        : []),
      ...(normal.amount !== null
        ? ([
            {
              ...inNormal,
              key: `${limit}.unit`,
              label: texts.expiration.unit,
              type: "choice",
              required: true,
              choices: unitChoices(),
            },
          ] satisfies Property[])
        : []),
      {
        ...inExpiration,
        key: `${time}.after.amount`,
        label: texts.expiration.after,
        type: "number",
        ...(!readOnly && { help: texts.expiration.help }),
      },
      ...(expires(step)
        ? ([
            {
              ...inExpiration,
              key: `${time}.after.unit`,
              label: texts.expiration.unit,
              type: "choice",
              required: true,
              choices: unitChoices(),
            },
            {
              ...inExpiration,
              key: `${time}.to`,
              label: texts.goesTo,
              type: "choice",
              required: true,
              choices: steps.map(({ id, name }) => ({ value: String(id), label: name })),
            },
          ] satisfies Property[])
        : []),
    ],
    values: {
      ...nameValues(step.labels, names),
      [`${at}.key`]: step.key,
      about,
      ...Object.fromEntries(fields.map(({ key }) => [FIELD + key, step.fields.includes(key)])),
      [`${limit}.amount`]: normal.amount,
      [`${limit}.unit`]: normal.unit,
      [`${time}.after.amount`]: expiration.amount,
      [`${time}.after.unit`]: expiration.unit,
      [`${time}.to`]: expiration.to === null ? null : String(expiration.to),
    },
    changed: (key, value) => {
      const labels = renamed(step.labels, key, value, names);
      if (labels) return { labels };
      if (key === `${at}.key`) return { key: String(value ?? "") };
      if (key === `${limit}.amount`) {
        return { normal: { ...normal, amount: typeof value === "number" ? value : null } };
      }
      if (key === `${limit}.unit`) return { normal: { ...normal, unit: value as WorkflowDelayUnit } };
      if (key === `${time}.after.amount`) {
        return { expiration: { ...expiration, amount: typeof value === "number" ? value : null } };
      }
      if (key === `${time}.after.unit`) {
        return { expiration: { ...expiration, unit: value as WorkflowDelayUnit } };
      }
      if (key === `${time}.to`) {
        return { expiration: { ...expiration, to: value === null || value === "" ? null : Number(value) } };
      }
      if (!key.startsWith(FIELD)) return null;
      const field = key.slice(FIELD.length);
      const others = step.fields.filter((one) => one !== field);
      return { fields: value ? [...others, field] : others };
    },
  };
}

/** Instead of an event: a button of the step. */
const BUTTON = "button";
/** Instead of an event: nothing but the records of the workflow. */
const RECORDS = "records";
/** Neither an object nor a field has this name. */
const NOTHING = "-";
/** Only the total matters. */
const ANY = "any";

/** Which guard of a case: its own, or one about the records that it waits for. */
export type CaseGuard = "guard" | "filter" | "met";

export const guardOfCase = (
  { records }: DraftCase,
  which: CaseGuard,
  guard: string | null,
): Partial<DraftCase> =>
  which === "guard"
    ? { guard }
    : { records: records && { ...records, [which === "met" ? "guard" : which]: guard } };

/** What a case waits for, among the records of the workflow. */
function recordsPart({
  by,
  records,
  at,
  group,
  objects,
  possible,
  guards,
  readOnly,
  onGuard,
  onLeave,
}: Pick<EventOptions, "objects" | "possible" | "guards" | "readOnly"> & {
  by: DraftEvent["by"];
  records: DraftRecords | null;
  at: string;
  /** Where it is shown. */
  group: string;
  onGuard: (which: CaseGuard, guard: string | null) => void;
  onLeave: (path: string, which: CaseGuard) => void;
}): Pick<Part<DraftRecords | null>, "properties" | "values"> & {
  /** `undefined` when the property is not one of these. */
  changed: (key: string, value: Value) => DraftRecords | null | undefined;
} {
  const texts = t.workflows.records;
  const places = `${at}.records`;
  const line = { group, readOnly } as const;
  const about = records?.object ?? "";
  const types = possible.includes(about) || !about ? possible : [...possible, about];
  const information = objects.find((one) => one.object === about)?.information ?? [];
  const numbers = information.filter(
    ({ key, kind, several, archived }) =>
      key === records?.field || (kind === "number" && !several && !archived),
  );
  const guard = (which: "filter" | "met", place: string, label: string, none: string, help?: string) => {
    const value = (which === "met" ? records?.guard : records?.filter) ?? undefined;
    const found = guards.guards.find(({ key }) => key === value);
    if (readOnly) {
      return {
        property: { ...line, key: place, label, type: "text" } satisfies Property,
        text: found ? named(found.labels) : (value ?? none),
      };
    }
    const { also: _, ...ofRecords } = guards;
    const source = {
      ...ofRecords,
      onChange: (guard: string | null) => onGuard(which, guard),
      onLeave: (to: string) => onLeave(to, which),
    };
    const options = { property: place, group, label, object: about, value, none };
    return { property: guardProperty(source, { ...options, ...(help && { help }) }), text: null };
  };
  const filter = guard("filter", `${places}.filter`, texts.filter, texts.noFilter);
  const met = guard(
    "met",
    `${places}.count.guard`,
    texts.guard,
    texts.chooseGuard,
    texts.guardHelp(objectText(objects, about)),
  );
  const counts = records?.quantity ?? null;
  const field = records?.field ?? "";
  return {
    properties: [
      {
        ...line,
        key: `${places}.object`,
        label: texts.title,
        type: "choice",
        required: true,
        ...(!readOnly && { help: texts.help }),
        choices: [
          ...(by === "records" ? [] : [{ value: NOTHING, label: texts.nothing }]),
          ...types.map((one) => ({ value: one, label: objectText(objects, one) })),
        ],
      },
      ...(!about
        ? []
        : ([
            filter.property,
            {
              ...line,
              key: `${places}.count.quantity`,
              label: texts.quantity,
              type: "choice",
              required: true,
              ...(counts === "all" && !readOnly && { help: texts.allHelp }),
              choices: (["all", "at_least", "none", ANY] as const).map((value) => ({
                value,
                label: texts.quantities[value],
              })),
            },
            ...(counts === "at_least"
              ? [
                  {
                    ...line,
                    key: `${places}.count.least`,
                    label: texts.least,
                    type: "number",
                    required: true,
                  } satisfies Property,
                ]
              : []),
            ...(counts ? [met.property] : []),
            {
              ...line,
              key: `${places}.total.field`,
              label: texts.total,
              type: "choice",
              required: true,
              ...(!readOnly && { help: texts.totalHelp }),
              choices: [
                { value: NOTHING, label: texts.noTotal },
                ...numbers.map(({ key, labels }) => ({ value: key, label: named(labels) })),
              ],
            },
            ...(field
              ? ([
                  {
                    ...line,
                    key: `${places}.total.is`,
                    label: texts.is,
                    type: "choice",
                    required: true,
                    choices: Object.entries(texts.bounds).map(([value, label]) => ({ value, label })),
                  },
                  {
                    ...line,
                    key: `${places}.total.value`,
                    label: texts.value,
                    type: "number",
                    required: true,
                  },
                ] satisfies Property[])
              : []),
          ] satisfies Property[])),
    ],
    values: {
      [`${places}.object`]: about || (by === "records" ? null : NOTHING),
      [`${places}.filter`]: filter.text,
      [`${places}.count.quantity`]: counts ?? ANY,
      [`${places}.count.least`]: records?.least ?? null,
      [`${places}.count.guard`]: met.text,
      [`${places}.total.field`]: field || NOTHING,
      [`${places}.total.is`]: records?.is ?? null,
      [`${places}.total.value`]: records?.value ?? null,
    },
    changed: (key, value) => {
      if (!key.startsWith(`${places}.`)) return undefined;
      const chosen = value === null || value === NOTHING ? "" : String(value);
      // Its guards and its fields are about another object.
      if (key === `${places}.object`) return chosen ? newRecords(chosen) : null;
      if (!records) return records;
      switch (key.slice(places.length + 1)) {
        case "count.quantity":
          return { ...records, quantity: chosen === ANY ? null : (chosen as WorkflowQuantity) };
        case "count.least":
          return { ...records, least: typeof value === "number" ? value : null };
        case "total.field":
          return { ...records, field: chosen };
        case "total.is":
          return { ...records, is: chosen as WorkflowBound };
        case "total.value":
          return { ...records, value: typeof value === "number" ? value : null };
        default:
          return records;
      }
    },
  };
}

interface EventOptions {
  tenant: TenantAccess;
  step: DraftStep;
  event: DraftEvent;
  /** Where its case of this rank is, in the words of the server. */
  at: (rank: number) => string;
  /** Where it can lead. */
  steps: { id: number; name: string }[];
  /** Those that it can wait for. */
  events: WorkflowEvent[];
  /** Type of record that follows the workflow. */
  object: string;
  objects: WidgetObject[];
  /** Types of records that it can wait for. */
  possible: string[];
  values: Values;
  /** What no two of the records that advance can have the same of. */
  singles: WorkflowSingle[];
  /** Nobody can have this event happen yet. */
  unsent: boolean;
  guards: Omit<GuardSource, "onChange" | "onLeave">;
  readOnly: boolean;
  /** Why the server refuses what is there. */
  problem: (place: string) => string | null;
  onChange: (more: Partial<DraftEvent>) => void;
  /** Goes to the page of a guard, that is chosen there for one of the cases. */
  onLeave: (path: string, one: number, which: CaseGuard) => void;
}

/** One of the steps that an event can lead to, and when. */
function casePart(options: EventOptions, one: DraftCase, rank: number): Part<DraftCase> {
  const { event, steps, values, guards, readOnly, onChange, onLeave } = options;
  const object = sourceOf(event) ?? options.object;
  const texts = t.workflows;
  const at = options.at(rank);
  const group = `case ${one.id}`;
  const several = event.cases.length > 1;
  const last = several && rank === event.cases.length - 1;
  const number = texts.texts.caseNumber(rank + 1);
  const set = (more: Partial<DraftCase>) => onChange(changedCase(event, one.id, more));
  const expected = recordsPart({
    ...options,
    by: event.by,
    records: one.records,
    at,
    group,
    onGuard: (which, guard) => set(guardOfCase(one, which, guard)),
    onLeave: (to, which) => onLeave(to, one.id, which),
  });
  const change = `${at}.change.`;
  const parts =
    event.by === "event" && canChange(event.event, object)
      ? changeParts(values, object, one.change)
      : [];
  const guard = guards.guards.find(({ key }) => key === one.guard);
  // What nothing stands for: it depends on the place of the case.
  const none = last ? texts.cases.last : several && isPlain(one) ? texts.cases.chooseGuard : texts.noCondition;
  const move = (by: -1 | 1) => onChange(movedCase(event, one.id, by));
  const title = isOtherwise(event, one) ? texts.texts.otherwise : texts.cases.condition;
  return {
    groups: [
      {
        key: group,
        label: several ? `${rank + 1}. ${title}` : texts.whereTo,
        ...(several && rank === 0 && { help: texts.inOrder }),
      },
    ],
    properties: [
      ...parts.map(
        ({ key, label, help, type, choices }): Property => ({
          key: change + key,
          label,
          group,
          readOnly,
          ...(!readOnly && { help }),
          ...(type === "choice" ? { type, choices } : { type }),
        }),
      ),
      readOnly
        ? ({
            key: `${at}.guard`,
            label: texts.cases.condition,
            group,
            type: "text",
            readOnly: true,
          } satisfies Property)
        : guardProperty(
            {
              ...guards,
              onChange: (guard) => set({ guard }),
              onLeave: (to) => onLeave(to, one.id, "guard"),
            },
            {
              property: `${at}.guard`,
              group,
              label: texts.cases.condition,
              object: options.object,
              value: one.guard ?? undefined,
              none,
            },
          ),
      ...expected.properties,
      {
        key: `${at}.to`,
        label: texts.goesTo,
        group,
        type: "choice",
        required: true,
        readOnly,
        choices: steps.map(({ id, name }) => ({ value: String(id), label: name })),
      },
      ...(several && !readOnly
        ? [
            {
              key: `${at} order`,
              label: texts.order,
              group,
              type: "custom",
              render: ({ id, ...labeled }) => (
                <fieldset id={id} aria-labelledby={labeled["aria-labelledby"]} className="row">
                  {([-1, 1] as const).map((by) => {
                    const name = by < 0 ? texts.earlier : texts.later;
                    return (
                      <Button
                        key={by}
                        idle={!canMove(event, one.id, by)}
                        aria-label={`${name}, ${number}`}
                        onClick={() => move(by)}
                      >
                        {name}
                      </Button>
                    );
                  })}
                  <Button
                    aria-label={`${texts.texts.removeCase}, ${number}`}
                    onClick={() => onChange({ cases: event.cases.filter(({ id }) => id !== one.id) })}
                  >
                    {texts.texts.removeCase}
                  </Button>
                </fieldset>
              ),
            } satisfies Property,
          ]
        : []),
    ],
    values: {
      ...expected.values,
      ...Object.fromEntries(
        parts.map(({ key, type, value }) => [
          change + key,
          value === "" ? null : type === "number" ? Number(value) : value,
        ]),
      ),
      [`${at}.guard`]: guard ? named(guard.labels) : (one.guard ?? none),
      [`${at}.to`]: one.to === null ? null : String(one.to),
    },
    changed: (key, value) => {
      const records = expected.changed(key, value);
      if (records !== undefined) return { records };
      const part = parts.find((one) => change + one.key === key);
      if (part) return { change: part.after(String(value ?? "")) };
      return key === `${at}.to` ? { to: value === null ? null : Number(value) } : null;
    },
  };
}

/** Instead of a link: what the event says. */
const VALUE = "value";
const LINK = "link";

/** Which record advances, when the event is not simply about it. */
function aimPart(options: EventOptions): Part<DraftEvent> {
  const { event, events, object, objects, values, singles, unsent, readOnly, problem, onChange } =
    options;
  const texts = t.workflows.arriving;
  const at = options.at(0);
  const found = events.find(({ name }) => name === event.event);
  const from = sourceOf(event);
  const none: Part<DraftEvent> = { groups: [], properties: [], values: {}, changed: () => null };
  if (event.by !== "event" || !(from || isOwn(event.event))) return none;
  const title = texts.which(objectText(objects, object));
  const line = { group: "aim", readOnly } as const;
  const sender: Property = {
    key: `${at}.follows`,
    label: t.workflows.origins.title,
    group: "aim",
    type: "custom",
    render: (control) => (
      <fieldset id={control.id} disabled={readOnly} aria-labelledby={control["aria-labelledby"]}>
        <Origins
          follows={event.follows}
          object={from ?? object}
          followed={object}
          objects={objects}
          labelledBy={control["aria-labelledby"]}
          help={texts.otherwise}
          problem={(one) => problem(`${at}.follows.${one}`)}
          onChange={(follows) => onChange({ follows })}
        />
      </fieldset>
    ),
  };
  const { matches } = event;
  const said = found ? (typeOf(values, targetOf(found))?.information ?? []).filter((one) => !isMeasured(one)) : [];
  const to = singles.find(({ key }) => key === matches?.to);
  const choice = ({ key, labels }: Pick<WorkflowSingle, "key" | "labels">) => ({
    value: key,
    label: named(labels),
  });
  /** One that is gone keeps its key. */
  const withChosen = (choices: { value: string; label: string }[], chosen: string | undefined) =>
    !chosen || choices.some(({ value }) => value === chosen)
      ? choices
      : [...choices, { value: chosen, label: chosen }];
  return {
    groups: [{ key: "aim", label: title, help: unsent ? texts.unsent : texts.alone }],
    properties: [
      ...(from
        ? []
        : [
            {
              ...line,
              key: "aim way",
              label: texts.how,
              type: "segmented",
              required: true,
              choices: [
                { value: LINK, label: texts.byLink },
                { value: VALUE, label: texts.byValue },
              ],
            } satisfies Property,
          ]),
      ...(matches
        ? ([
            {
              ...line,
              key: `${at}.matches.to`,
              label: texts.itsField(objectText(objects, object)),
              type: "choice",
              required: true,
              help: singles.length > 0 ? texts.singleHelp : texts.noSingle,
              choices: withChosen(singles.map(choice), matches.to),
            },
            {
              ...line,
              key: `${at}.matches.field`,
              label: texts.eventField,
              type: "choice",
              required: true,
              help: texts.eventFieldHelp,
              choices: withChosen(
                said.filter(({ kind, archived }) => !archived && (!to || to.kind === kind)).map(choice),
                matches.field,
              ),
            },
          ] satisfies Property[])
        : [sender]),
    ],
    values: {
      "aim way": matches ? VALUE : LINK,
      [`${at}.matches.to`]: matches?.to || null,
      [`${at}.matches.field`]: matches?.field || null,
    },
    changed: (key, value) => {
      if (key === "aim way") {
        return value === VALUE
          ? { follows: {}, matches: { field: "", to: singles.length === 1 ? singles[0]!.key : "" } }
          : { matches: null };
      }
      if (!matches) return null;
      const chosen = String(value ?? "");
      if (key === `${at}.matches.to`) return { matches: { ...matches, to: chosen } };
      return key === `${at}.matches.field` ? { matches: { ...matches, field: chosen } } : null;
    },
  };
}

/** What happens, then where it leads. */
export function eventPart(asked: EventOptions): Part<DraftEvent> {
  const { guards: source, objects } = asked;
  const also = arrivingSubjects(asked.event, source.also ?? [], asked.events, objects, asked.object);
  const options = { ...asked, guards: { ...source, also } };
  const { tenant, step, event, events, object, possible, readOnly } = options;
  const texts = t.workflows;
  const at = options.at(0);
  const names = `${at}.button.labels.`;
  const sentence = `${at}.otherwise.`;
  const isButton = event.by === "button";
  const tells = canDoNothing(event);
  const required = isButton && event.cases.some(({ guard }) => guard !== null);
  const aim = aimPart(options);
  const cases = event.cases.map((one, rank) => ({ id: one.id, part: casePart(options, one, rank) }));
  // Two at a step are never about the same thing.
  const isFree = (by: DraftEvent["by"], name = "") => {
    const other = eventLike(step, { by, event: name });
    return !other || other.id === event.id;
  };
  return {
    groups: [
      { key: "general", label: texts.event },
      ...aim.groups,
      ...(isButton || tells ? translations(tenant) : []),
      ...cases.flatMap(({ part }) => part.groups),
    ],
    properties: [
      {
        key: `${at}.event`,
        label: texts.happens,
        group: "general",
        type: "choice",
        required: true,
        readOnly,
        ...(isButton && { help: texts.aButtonHelp }),
        choices: [
          // From before buttons were those of the pages: none is added.
          ...(isButton ? [{ value: BUTTON, label: texts.aButton }] : []),
          ...(isFree("records") ? [{ value: RECORDS, label: texts.recordsReady }] : []),
          ...eventChoices(
            events.filter(({ name }) => isFree("event", name)),
            event.event,
          ).map((one) => ({ ...one, group: one.group ?? texts.event })),
        ],
      },
      ...aim.properties,
      ...(isButton ? textProperties(tenant, readOnly, names, texts.buttonName) : []),
      // Set in the middle.
      ...(isButton
        ? [
            {
              key: "asks",
              label: texts.asking.title,
              group: "general",
              type: "text" as const,
              readOnly: true as const,
            },
          ]
        : []),
      ...(tells
        ? textProperties(
            tenant,
            readOnly,
            sentence,
            texts.sentence,
            isButton ? texts.sentenceHelp : texts.sentenceHelpEvent,
          ).map(
            (property) =>
              // The records tell by themselves what is missing, and nobody waits for an event.
              (required ? property : { ...property, required: false }) as Property,
          )
        : []),
      ...cases.flatMap(({ part }) => part.properties),
    ],
    values: {
      [`${at}.event`]: event.by === "event" ? event.event || null : event.by,
      ...aim.values,
      ...nameValues(event.button, names),
      ...(isButton && { asks: texts.asking.count(event.asks.length) }),
      ...nameValues(event.otherwise, sentence),
      ...Object.assign({}, ...cases.map(({ part }) => part.values)),
    },
    changed: (key, value) => {
      const button = renamed(event.button, key, value, names);
      if (button) return { button };
      const otherwise = renamed(event.otherwise, key, value, sentence);
      if (otherwise) {
        return { otherwise, cases: event.cases.map((one) => ({ ...one, told: null })) };
      }
      if (key === `${at}.event`) {
        const by = value === RECORDS || value === BUTTON ? value : "event";
        const name = by === "event" ? String(value ?? "") : "";
        const chosen = events.find((one) => one.name === name);
        const next = { event: name, ...firstAim(chosen, objects, object) };
        return {
          by,
          ...next,
          cases: event.cases.map((one) => ({
            ...one,
            change: by === "event" && canChange(name, sourceOf(next) ?? object) ? one.change : null,
            ...(by === "records" && { records: one.records ?? newRecords(possible[0] ?? "") }),
          })),
        };
      }
      const aimed = aim.changed(key, value);
      if (aimed) return aimed;
      for (const { id, part } of cases) {
        const more = part.changed(key, value);
        if (more) return changedCase(event, id, more);
      }
      return null;
    },
  };
}

const unitChoices = () =>
  (["minute", "hour", "day"] as const).map((value) => ({
    value,
    label: t.workflows.expiration.units[value],
  }));

/** On the right of the fields of an action: what it calls, on what, and when. */
export function actionPart({
  action,
  at,
  objects,
  possible,
  about: worksOn,
  events,
  automations,
  guards,
  object,
  service,
  readOnly,
}: {
  action: DraftAction;
  at: string;
  objects: WidgetObject[];
  /** Types of records that it can make. */
  possible: string[];
  /** Those that the others can work on, when it is not always the one that follows it. */
  about?: string[];
  /** Those that it can send. */
  events: Sendable[];
  /** Those that it can start. */
  automations: Startable[];
  guards: Omit<GuardSource, "onChange">;
  /** Type of record that follows the workflow. */
  object: string;
  /** Name of the service. */
  service: string;
  readOnly: boolean;
}): Part<DraftAction> & { guardProperty: (onChange: GuardSource["onChange"]) => Property } {
  const texts = t.workflows;
  const creates = action.service === CREATE;
  const outside = isOutside(action.service);
  /** On a record that is there already, whose type is told. */
  const works = !creates && !outside && ![START, WAIT].includes(action.service);
  const automation = action.context.automation ?? "";
  const startable = automations.map(({ target, labels, group }) => ({
    value: target,
    label: named(labels),
    group: named(group),
  }));
  if (automation && !automations.some(({ target }) => target === automation)) {
    startable.push({ value: automation, label: automation, group: "" });
  }
  const about = action.context.object ?? "";
  /** Whether a duplicate rule can tell that it is there already. */
  const isTold = objects.find((one) => one.object === about)?.told_apart;
  const field = action.context.field ?? "";
  const event = action.context.event ?? "";
  const guard = guards.guards.find(({ key }) => key === action.guard);
  const types = possible.includes(about) || !about ? possible : [...possible, about];
  const information = objects.find((one) => one.object === about)?.information ?? [];
  const fields = information.filter(({ key, archived }) => !archived || key === field);
  const sendable = events.map(({ target, labels, module }) => ({
    value: target,
    label: named(labels),
    group: named(module),
  }));
  if (event && !events.some(({ target }) => target === event)) {
    sendable.push({ value: event, label: event, group: "" });
  }
  const choice = { group: "general", type: "choice", required: true, readOnly } as const;
  const { after } = action;
  const inWhen = { group: "when", required: true, readOnly } as const;
  return {
    groups: [
      ...(after ? [{ key: "when", label: texts.timed.when }] : []),
      { key: "general", label: t.objects.general },
    ],
    properties: [
      ...(after
        ? ([
            {
              ...inWhen,
              key: `${at}.after.amount`,
              label: texts.timed.after,
              type: "number",
              ...(!readOnly && { help: texts.timed.help }),
            },
            {
              ...inWhen,
              key: `${at}.after.unit`,
              label: texts.expiration.unit,
              type: "choice",
              choices: unitChoices(),
            },
          ] satisfies Property[])
        : []),
      {
        key: `${at}.service`,
        label: texts.service,
        group: "general",
        type: "text",
        readOnly: true,
        ...(outside && { help: after ? texts.timed.outsideHelp : texts.outsideHelp }),
      },
      ...(creates
        ? [
            {
              ...choice,
              key: `${at}.context.object`,
              label: texts.object,
              help: texts.createHelp,
              choices: types.map((one) => ({ value: one, label: objectText(objects, one) })),
            } satisfies Property,
            {
              ...choice,
              key: `${at}.find_first`,
              label: texts.finding.label,
              choices: [
                { value: "false", label: texts.finding.create },
                { value: "true", label: texts.finding.find },
              ],
              ...(action.find_first && {
                help: isTold === false ? texts.finding.noRule : texts.finding.help,
              }),
            } satisfies Property,
          ]
        : []),
      ...(works && worksOn
        ? [
            {
              ...choice,
              key: `${at}.context.object`,
              label: texts.object,
              choices: [...new Set([...worksOn, ...(about ? [about] : [])])].map((one) => ({
                value: one,
                label: objectText(objects, one),
              })),
            } satisfies Property,
          ]
        : []),
      ...(works && !worksOn
        ? [
            {
              key: `${at}.context.object`,
              label: texts.object,
              group: "general",
              type: "text",
              readOnly: true,
            } satisfies Property,
          ]
        : []),
      ...(action.service === FILL
        ? [
            {
              ...choice,
              key: `${at}.context.field`,
              label: texts.fieldToFill,
              choices: fields.map(({ key, labels }) => ({ value: key, label: named(labels) })),
            } satisfies Property,
          ]
        : []),
      ...(action.service === SEND
        ? [
            {
              ...choice,
              key: `${at}.context.event`,
              label: texts.event,
              choices: sendable,
              ...(!readOnly && { help: events.length > 0 ? texts.sending.help : t.buttons.noEvent }),
            } satisfies Property,
          ]
        : []),
      ...(action.service === START
        ? [
            {
              ...choice,
              key: `${at}.context.automation`,
              label: texts.automation,
              choices: startable,
              ...(!readOnly && { help: automations.length > 0 ? texts.automationHelp : texts.noAutomation }),
            } satisfies Property,
          ]
        : []),
      ...(readOnly
        ? [
            {
              key: `${at}.guard`,
              label: texts.condition,
              group: "general",
              type: "text",
              readOnly: true,
            } satisfies Property,
          ]
        : []),
    ],
    guardProperty: (onChange) =>
      guardProperty(
        { ...guards, onChange },
        {
          property: `${at}.guard`,
          group: "general",
          label: texts.condition,
          object,
          value: action.guard ?? undefined,
          none: texts.noCondition,
          help: texts.conditionHelp,
        },
      ),
    values: {
      ...(after && { [`${at}.after.amount`]: after.amount, [`${at}.after.unit`]: after.unit }),
      [`${at}.service`]: service,
      [`${at}.context.object`]: creates || worksOn ? about || null : objectText(objects, about),
      [`${at}.find_first`]: String(action.find_first ?? false),
      [`${at}.context.field`]: field || null,
      [`${at}.context.event`]: event || null,
      [`${at}.context.automation`]: automation || null,
      [`${at}.guard`]: guard ? named(guard.labels) : (action.guard ?? texts.noCondition),
    },
    changed: (key, value) => {
      if (after && key === `${at}.after.amount`) {
        return { after: { ...after, amount: typeof value === "number" ? value : null } };
      }
      if (after && key === `${at}.after.unit`) {
        return { after: { ...after, unit: value as WorkflowDelayUnit } };
      }
      const chosen = String(value ?? "");
      if (key === `${at}.find_first`) return { find_first: chosen === "true" };
      const context: DraftAction["context"] = {};
      const values: DraftAction["values"] = {};
      if (key === `${at}.context.automation`) {
        if (chosen) context.automation = chosen;
        const one = automations.find(({ target }) => target === chosen);
        // On the same record, if it is of the type that it is about.
        if (one?.object === object) values.record = { mode: "link", source: FOLLOWED };
        return { context, values };
      }
      // Neither has the same fields as before.
      if (key === `${at}.context.object`) {
        if (chosen) context.object = chosen;
        return { context, values };
      }
      if (key === `${at}.context.field` || key === `${at}.context.event`) {
        context.object = about;
        if (chosen) context[key.endsWith("event") ? "event" : "field"] = chosen;
        if (action.values.record) values.record = action.values.record;
        return { context, values };
      }
      return null;
    },
  };
}
