/** On the right of a workflow: a step, or what leads from one to another. */
import type { Labels } from "../../api/types/Labels.ts";
import type { TenantAccess } from "../../api/types/TenantAccess.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import { languagesOf } from "../../core/languages.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { capital, languageName } from "../../i18n/words.ts";
import type { Group, Property, Value } from "../../property-grid/index.ts";
import type { Known as Values } from "../guards/definition.ts";
import type { WorkflowBound } from "../../api/types/WorkflowBound.ts";
import type { WorkflowQuantity } from "../../api/types/WorkflowQuantity.ts";
import { type GuardSource, guardProperty } from "../guards/guardProperty.tsx";
import { nameValues, renamed, translations } from "../schemas/objects/Grid.tsx";
import { CREATE, FILL, FOLLOWED, isOutside, objectText, SEND, START, WAIT } from "./actions.ts";
import type { Startable } from "./automations/starting.ts";
import { canChange, changeParts } from "./change.ts";
import { type DraftAction, type DraftRecords, type DraftStep, type DraftWay, newRecords } from "./draft.ts";
import type { Sendable } from "./sending.ts";
import { eventChoices, type Known, wayText } from "./words.ts";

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
  readOnly,
  textOf,
  openWay,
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
  readOnly: boolean;
  textOf: (action: DraftAction) => string;
  openWay: (way: number) => void;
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
    const actions = step.actions[moment];
    return {
      key: moment,
      label: texts.moments[moment],
      ...(actions.length === 0 && !readOnly && { help: texts.noAction }),
      rows: {
        items: [
          ...actions.map((action, rank) => ({
            key: String(action.id),
            label: `${rank + 1}. ${textOf(action)}`,
            ...(action.guard !== null && { detail: texts.conditional }),
          })),
          ...(readOnly ? [] : [{ key: ADD, label: `+ ${texts.addAction}` }]),
        ],
        empty: texts.noAction,
        onOpen: (key) => openAction(moment, key === ADD ? null : Number(key)),
      },
    };
  };
  // Nothing leaves the last step.
  const leaves = step.ways.length > 0 || step.actions.exit.length > 0;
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
      ...(leaves ? [done("exit")] : []),
      {
        key: "ways",
        label: texts.waysOut,
        rows: {
          items: step.ways.map((way) => ({
            key: String(way.id),
            label: texts.way(nameOf(way.to)),
            detail: wayText(known, way),
          })),
          empty: texts.isEnd,
          onOpen: (key) => openWay(Number(key)),
        },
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
        required: !step.saved,
        readOnly: readOnly || step.saved,
        ...(!step.saved && { help: texts.keyHelp }),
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
    ],
    values: {
      ...nameValues(step.labels, names),
      [`${at}.key`]: step.key,
      about,
      ...Object.fromEntries(fields.map(({ key }) => [FIELD + key, step.fields.includes(key)])),
    },
    changed: (key, value) => {
      const labels = renamed(step.labels, key, value, names);
      if (labels) return { labels };
      if (key === `${at}.key`) return { key: String(value ?? "") };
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
const NOWHERE = "";
/** Neither an object nor a field has this name. */
const NOTHING = "-";
/** Only the total matters. */
const ANY = "any";

/** Which guard of a way: its own, or one about the records that it waits for. */
export type WayGuard = "guard" | "filter" | "met";

export const guardOfWay = (way: DraftWay, which: WayGuard, guard: string | null): Partial<DraftWay> =>
  which === "guard"
    ? { guard }
    : { records: way.records && { ...way.records, [which === "met" ? "guard" : which]: guard } };

/** What a way waits for, among the records of the workflow. */
function recordsPart({
  way: { by, records },
  at,
  objects,
  possible,
  guards,
  readOnly,
  onGuard,
  onLeave,
}: Pick<WayOptions, "way" | "at" | "objects" | "possible" | "guards" | "readOnly" | "onGuard" | "onLeave">): Pick<
  Part<DraftRecords | null>,
  "properties" | "values"
> & {
  /** `undefined` when the property is not one of these. */
  changed: (key: string, value: Value) => DraftRecords | null | undefined;
} {
  const texts = t.workflows.records;
  const places = `${at}.records`;
  const line = { group: "general", readOnly } as const;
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
    const options = { property: place, group: "general", label, object: about, value, none };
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

interface WayOptions {
  tenant: TenantAccess;
  way: DraftWay;
  at: string;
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
  guards: Omit<GuardSource, "onChange" | "onLeave">;
  readOnly: boolean;
  onGuard: (which: WayGuard, guard: string | null) => void;
  /** Goes to the page of a guard, that is chosen there. */
  onLeave: (path: string, which: WayGuard) => void;
}

export function wayPart(options: WayOptions): Part<DraftWay> {
  const { tenant, way, at, steps, events, object, values, guards, readOnly } = options;
  const texts = t.workflows;
  const names = `${at}.button.labels.`;
  const otherwise = `${at}.otherwise.`;
  const isButton = way.by === "button";
  const expected = recordsPart(options);
  const waits = way.guard !== null || way.records !== null;
  const text = (labels: Labels, prefix: string) => nameValues(labels, prefix);
  const change = `${at}.change.`;
  const parts =
    way.by === "event" && canChange(way.event, object) ? changeParts(values, object, way.change) : [];
  const guard = guards.guards.find(({ key }) => key === way.guard);
  return {
    groups: [
      { key: "general", label: t.objects.general },
      ...(isButton || waits ? translations(tenant) : []),
    ],
    properties: [
      {
        key: `${at}.event`,
        label: texts.when,
        group: "general",
        type: "choice",
        required: true,
        readOnly,
        choices: [
          { value: BUTTON, label: texts.whenButton },
          { value: RECORDS, label: texts.records.whenReady },
          ...eventChoices(events, way.event).map((one) => ({ ...one, group: one.group ?? texts.event })),
        ],
      },
      ...(isButton ? textProperties(tenant, readOnly, names, texts.buttonName) : []),
      ...parts.map(
        ({ key, label, help, type, choices }): Property => ({
          key: change + key,
          label,
          group: "general",
          readOnly,
          ...(!readOnly && { help }),
          ...(type === "choice" ? { type, choices } : { type }),
        }),
      ),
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
        : [
            guardProperty(
              {
                ...guards,
                onChange: (guard) => options.onGuard("guard", guard),
                onLeave: (to) => options.onLeave(to, "guard"),
              },
              {
                property: `${at}.guard`,
                group: "general",
                label: texts.condition,
                object,
                value: way.guard ?? undefined,
                none: texts.noCondition,
              },
            ),
          ]),
      ...expected.properties,
      ...(waits
        ? textProperties(tenant, readOnly, otherwise, texts.otherwise, texts.otherwiseHelp).map(
            (property) =>
              // The records tell by themselves what is missing.
              (isButton && way.guard !== null ? property : { ...property, required: false }) as Property,
          )
        : []),
      {
        key: `${at}.to`,
        label: texts.goesTo,
        group: "general",
        type: "choice",
        required: true,
        readOnly,
        choices: steps.map(({ id, name }) => ({ value: String(id), label: name })),
      },
    ],
    values: {
      [`${at}.event`]: way.by === "event" ? way.event || null : way.by,
      ...expected.values,
      ...Object.fromEntries(
        parts.map(({ key, type, value }) => [
          change + key,
          value === "" ? null : type === "number" ? Number(value) : value,
        ]),
      ),
      ...text(way.button, names),
      [`${at}.guard`]: guard ? named(guard.labels) : (way.guard ?? texts.noCondition),
      ...text(way.otherwise, otherwise),
      [`${at}.to`]: way.to === null ? null : String(way.to),
    },
    changed: (key, value) => {
      const button = renamed(way.button, key, value, names);
      if (button) return { button };
      const sentence = renamed(way.otherwise, key, value, otherwise);
      if (sentence) return { otherwise: sentence };
      const records = expected.changed(key, value);
      if (records !== undefined) return { records };
      if (key === `${at}.event`) {
        if (value === RECORDS) {
          const records = way.records ?? newRecords(options.possible[0] ?? "");
          return { by: "records", event: "", change: null, records };
        }
        return value === BUTTON
          ? { by: "button", event: "", change: null }
          : {
              by: "event",
              event: String(value ?? ""),
              change: canChange(String(value), object) ? way.change : null,
            };
      }
      const part = parts.find((one) => change + one.key === key);
      if (part) return { change: part.after(String(value ?? "")) };
      if (key === `${at}.to`) return { to: value === null || value === NOWHERE ? null : Number(value) };
      return null;
    },
  };
}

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
  return {
    groups: [{ key: "general", label: t.objects.general }],
    properties: [
      {
        key: `${at}.service`,
        label: texts.service,
        group: "general",
        type: "text",
        readOnly: true,
        ...(outside && { help: texts.outsideHelp }),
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
      [`${at}.service`]: service,
      [`${at}.context.object`]: creates || worksOn ? about || null : objectText(objects, about),
      [`${at}.context.field`]: field || null,
      [`${at}.context.event`]: event || null,
      [`${at}.context.automation`]: automation || null,
      [`${at}.guard`]: guard ? named(guard.labels) : (action.guard ?? texts.noCondition),
    },
    changed: (key, value) => {
      const chosen = String(value ?? "");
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
