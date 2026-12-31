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
import { type GuardSource, guardProperty } from "../guards/guardProperty.tsx";
import { nameValues, renamed, translations } from "../schemas/objects/Grid.tsx";
import { CREATE, FILL, objectText } from "./actions.ts";
import { canChange, changeParts } from "./change.ts";
import type { DraftAction, DraftStep, DraftWay } from "./draft.ts";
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
const NOWHERE = "";

export function wayPart({
  tenant,
  way,
  at,
  steps,
  events,
  object,
  values,
  guards,
  readOnly,
}: {
  tenant: TenantAccess;
  way: DraftWay;
  at: string;
  /** Where it can lead. */
  steps: { id: number; name: string }[];
  /** Those that it can wait for. */
  events: WorkflowEvent[];
  /** Type of record that follows the workflow. */
  object: string;
  values: Values;
  guards: Omit<GuardSource, "onChange">;
  readOnly: boolean;
}): Part<DraftWay> & { guardProperty: (onChange: GuardSource["onChange"]) => Property } {
  const texts = t.workflows;
  const names = `${at}.button.labels.`;
  const otherwise = `${at}.otherwise.`;
  const isButton = way.by === "button";
  const text = (labels: Labels, prefix: string) => nameValues(labels, prefix);
  const change = `${at}.change.`;
  const parts =
    !isButton && canChange(way.event, object) ? changeParts(values, object, way.change) : [];
  const guard = guards.guards.find(({ key }) => key === way.guard);
  return {
    groups: [
      { key: "general", label: t.objects.general },
      ...(isButton || way.guard !== null ? translations(tenant) : []),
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
          ...eventChoices(events, way.event).map((one) => ({ ...one, group: one.group ?? texts.event })),
        ],
      },
      ...(isButton
        ? [
            ...textProperties(tenant, readOnly, names, texts.buttonName),
            {
              key: `${at}.button.confirm`,
              label: texts.confirm,
              group: "general",
              type: "check",
              disabled: readOnly,
            } satisfies Property,
          ]
        : []),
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
        : []),
      ...(way.guard === null
        ? []
        : textProperties(tenant, readOnly, otherwise, texts.otherwise, texts.otherwiseHelp).map(
            (property) => (isButton ? property : { ...property, required: false }) as Property,
          )),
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
    guardProperty: (onChange) =>
      guardProperty(
        { ...guards, onChange },
        {
          property: `${at}.guard`,
          group: "general",
          label: texts.condition,
          object,
          value: way.guard ?? undefined,
          none: texts.noCondition,
        },
      ),
    values: {
      [`${at}.event`]: isButton ? BUTTON : way.event || null,
      ...Object.fromEntries(
        parts.map(({ key, type, value }) => [
          change + key,
          value === "" ? null : type === "number" ? Number(value) : value,
        ]),
      ),
      ...text(way.button, names),
      [`${at}.button.confirm`]: way.confirm,
      [`${at}.guard`]: guard ? named(guard.labels) : (way.guard ?? texts.noCondition),
      ...text(way.otherwise, otherwise),
      [`${at}.to`]: way.to === null ? null : String(way.to),
    },
    changed: (key, value) => {
      const button = renamed(way.button, key, value, names);
      if (button) return { button };
      const sentence = renamed(way.otherwise, key, value, otherwise);
      if (sentence) return { otherwise: sentence };
      if (key === `${at}.event`) {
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
      if (key === `${at}.button.confirm`) return { confirm: value === true };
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
  guards: Omit<GuardSource, "onChange">;
  /** Type of record that follows the workflow. */
  object: string;
  /** Name of the service. */
  service: string;
  readOnly: boolean;
}): Part<DraftAction> & { guardProperty: (onChange: GuardSource["onChange"]) => Property } {
  const texts = t.workflows;
  const creates = action.service === CREATE;
  const about = action.context.object ?? "";
  const field = action.context.field ?? "";
  const guard = guards.guards.find(({ key }) => key === action.guard);
  const types = possible.includes(about) || !about ? possible : [...possible, about];
  const information = objects.find((one) => one.object === about)?.information ?? [];
  const fields = information.filter(({ key, archived }) => !archived || key === field);
  const choice = { group: "general", type: "choice", required: true, readOnly } as const;
  return {
    groups: [{ key: "general", label: t.objects.general }],
    properties: [
      { key: `${at}.service`, label: texts.service, group: "general", type: "text", readOnly: true },
      creates
        ? {
            ...choice,
            key: `${at}.context.object`,
            label: texts.object,
            help: texts.createHelp,
            choices: types.map((one) => ({ value: one, label: objectText(objects, one) })),
          }
        : {
            key: `${at}.context.object`,
            label: texts.object,
            group: "general",
            type: "text",
            readOnly: true,
          },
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
      [`${at}.context.object`]: creates ? about || null : objectText(objects, about),
      [`${at}.context.field`]: field || null,
      [`${at}.guard`]: guard ? named(guard.labels) : (action.guard ?? texts.noCondition),
    },
    changed: (key, value) => {
      const chosen = String(value ?? "");
      const context: DraftAction["context"] = {};
      const values: DraftAction["values"] = {};
      // Neither has the same fields as before.
      if (key === `${at}.context.object`) {
        if (chosen) context.object = chosen;
        return { context, values };
      }
      if (key === `${at}.context.field`) {
        context.object = about;
        if (chosen) context.field = chosen;
        if (action.values.record) values.record = action.values.record;
        return { context, values };
      }
      return null;
    },
  };
}
