/** What the actions of a workflow can be given, and what the screens say of them. */
import type { Labels } from "../../api/types/Labels.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { ServiceOffer } from "../../api/types/ServiceOffer.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowActionName } from "../../api/types/WorkflowActionName.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowMoment } from "../../api/types/WorkflowMoment.ts";
import type { WorkflowRelation } from "../../api/types/WorkflowRelation.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import type { Insertable } from "./Composer.tsx";
import { type DraftAction, type DraftStep, expires, inTime, MOMENTS, nextOf, type WorkflowDraft } from "./draft.ts";
import { arrivedPlace, isOwn, originPlaces } from "./origins.ts";
import { isBlank, outline } from "./texts.ts";

export const CREATE = "crm:create_record";
export const FILL = "crm:fill_field";
export const ASSIGN = "crm:assign_owner";
export const SEND = "crm:send_event";
export const WAIT = "crm:wait";
export const START = "crm:start_automation";

/** The record that follows the workflow, as a source. */
export const FOLLOWED = "record";

/** Whether a service is written in Rust: what it gives is for the actions that come after. */
export const isRust = (service: string) => /^m_[^:]+\.rust:/.test(service);

/** Whether a service leaves the CRM: those of the modules do. It is called last. */
export const isOutside = (service: string) => service.startsWith("m_") && !isRust(service);

/** A new call of a service, on the record that follows the workflow unless it makes one. */
export function called(service: string, object: string): Pick<DraftAction, "service" | "context" | "values"> {
  // They work on no record.
  if (service === WAIT) {
    const values = { amount: { mode: "constant", value: 1 }, unit: { mode: "constant", value: "hours" } } as const;
    return { service, context: {}, values };
  }
  if (service === CREATE || service === START || service.startsWith("m_")) return { service, context: {}, values: {} };
  return {
    service,
    context: { object },
    values: { record: { mode: "link", source: FOLLOWED } },
  };
}

type Objects = Pick<WidgetObject, "object" | "one" | "information">[];

export function objectText(objects: Objects, object: string | undefined): string {
  if (!object) return t.workflows.toChoose;
  const found = objects.find((one) => one.object === object);
  return found ? capital(named(found.one)) : object;
}

/** The name that it gives to its record: what is always the same in it. */
function givenName({ values }: DraftAction): string {
  const fill = values.name ?? values.last_name;
  if (fill?.mode === "text") return outline(fill.text);
  return fill?.mode === "constant" && typeof fill.value === "string" ? fill.value.trim() : "";
}

/** « Ticket « Livrer la tireuse » ». */
export function madeText(action: DraftAction, objects: Objects): string {
  const [object, name] = [objectText(objects, action.context.object), givenName(action)];
  return name ? t.workflows.recordNamed(object, name) : object;
}

/**
 * « Créer une fiche : Ticket « Livrer la tireuse » ». `names`: those of the services, of the
 * events and of the automations, by their full names.
 */
export function actionText(action: DraftAction, objects: Objects, names: Record<string, Labels> = {}): string {
  const texts = t.workflows.does;
  switch (action.service) {
    case CREATE:
      return (action.find_first ? texts.findOrCreate : texts.create)(madeText(action, objects));
    case FILL: {
      const { object, field } = action.context;
      const known = objects.find((one) => one.object === object)?.information;
      const labels = known?.find(({ key }) => key === field)?.labels;
      return texts.fill(labels ? named(labels) : (field ?? t.workflows.toChoose));
    }
    case ASSIGN:
      return texts.assign;
    case SEND: {
      const { event } = action.context;
      const labels = event ? names[event] : undefined;
      return texts.send(labels ? named(labels) : (event ?? t.workflows.toChoose));
    }
    case START: {
      const { automation } = action.context;
      const labels = automation ? names[automation] : undefined;
      return texts.start(labels ? named(labels) : (automation ?? t.workflows.toChoose));
    }
    default: {
      const labels = names[action.service];
      return labels ? named(labels) : action.service;
    }
  }
}

/** The same, of one that the server names: on a record, and in its history. */
export function toldAction({ service, labels, target, name }: WorkflowActionName): string {
  const texts = t.workflows.does;
  const what = target && named(target);
  if (what) {
    switch (service) {
      case CREATE:
        return texts.create(name ? t.workflows.recordNamed(capital(what), name) : capital(what));
      case FILL:
        return texts.fill(what);
      case SEND:
        return texts.send(what);
      case START:
        return texts.start(what);
    }
  }
  return named(labels) || service;
}

/** Where an action is. */
export interface Spot {
  step: DraftStep;
  moment: WorkflowMoment;
  /** Among those of this moment, as they are done. */
  rank: number;
}

/** A record that is only known when the action is done. */
export interface Place {
  /** As the server knows it: `made.action_1`. */
  key: string;
  object: string;
  label: string;
  /** Its own, if no service tells them: those of an event. */
  fields?: ServiceField[];
}

/** Who makes the passage: no record, and nobody when time or a program does. */
export const PERSON = "person";

export const personPlace = (fields: ServiceField[]): Place => ({
  key: PERSON,
  object: PERSON,
  label: t.workflows.person,
  fields,
});

/** Whether a value comes from whoever makes the passage, in whole or in part. */
export const readsPerson = (values: Record<string, PresetFill>) =>
  // Every source is written the same, however deep it is.
  JSON.stringify(values).includes(`"source":"${PERSON}.`);

/** Whether a record can enter a step without anyone: by itself, in time, or as it starts. */
export const reachedAlone = ({ steps, starts }: WorkflowDraft, step: DraftStep): boolean =>
  (steps[0]?.id === step.id && starts.length > 0) ||
  steps.some(
    (one) =>
      (expires(one) && one.expiration.to === step.id) ||
      one.events.some(({ by, cases }) => by !== "button" && cases.some(({ to }) => to === step.id)),
  );

/** Whether one can leave it so. */
const leftAlone = (step: DraftStep): boolean =>
  expires(step) || step.events.some(({ by }) => by !== "button");

/** Whether nobody may be there when these are done. */
export const maybeNobody = (draft: WorkflowDraft, step: DraftStep, moment: WorkflowMoment) =>
  moment === "exit" ? leftAlone(step) : reachedAlone(draft, step);

/** What a service written in Rust gave, for what comes after. `null` for another one. */
export function resultPlace(
  { key, service }: Pick<DraftAction, "key" | "service">,
  offers: Pick<ServiceOffer, "name" | "labels" | "results">[],
  placed: (name: string) => string,
): Place | null {
  const offer = isRust(service) && offers.find(({ name }) => name === service);
  if (!offer) return null;
  return { key: `result.${key}`, object: service, label: placed(named(offer.labels)), fields: offer.results };
}

/** Whether something leads from the end of a step to another one, maybe itself. */
function leads(steps: DraftStep[], from: DraftStep, to: DraftStep): boolean {
  const seen = new Set<number>();
  const next = nextOf(from);
  while (next.length > 0) {
    const id = next.pop();
    if (id === undefined || seen.has(id)) continue;
    if (id === to.id) return true;
    seen.add(id);
    const step = steps.find((step) => step.id === id);
    if (step) next.push(...nextOf(step));
  }
  return false;
}

/** Where a value can come from there. The server checks the same. */
export function placesAt(
  draft: WorkflowDraft,
  spot: Spot,
  object: string,
  relations: WorkflowRelation[],
  events: WorkflowEvent[],
  objects: Objects,
  /** What is known of whoever makes the passage. */
  person: ServiceField[] = [],
  /** The services that are known, for what those in Rust give. */
  offers: Pick<ServiceOffer, "name" | "labels" | "results">[] = [],
): Place[] {
  const texts = t.workflows;
  const name = objectText(objects, object);
  const places: Place[] = [
    { key: FOLLOWED, object, label: texts.followedOne(name) },
    ...relations.map((one) => ({
      key: one.key,
      object: one.object,
      label: texts.eventOf(name, named(one.labels)),
    })),
  ];
  for (const step of draft.steps) {
    const here = step.id === spot.step.id;
    if (!here && !leads(draft.steps, step, spot.step)) continue;
    for (const moment of MOMENTS) {
      inTime(step.actions[moment]).forEach((action, rank) => {
        const before =
          !here ||
          (moment === spot.moment
            ? rank < spot.rank
            : MOMENTS.indexOf(moment) < MOMENTS.indexOf(spot.moment));
        if (!before) return;
        const placed = (what: string) => {
          const numbered = texts.actionNumber(rank + 1, what);
          return here && moment === spot.moment
            ? numbered
            : texts.passedStep(texts.momentOf[moment](named(step.labels) || texts.unnamed), numbered);
        };
        const given = here && resultPlace(action, offers, placed);
        if (given) places.push(given);
        if (action.service !== CREATE || !action.context.object) return;
        places.push({
          key: `made.${action.key}`,
          object: action.context.object,
          label: placed(madeText(action, objects)),
        });
      });
    }
  }
  const names = new Set([
    ...(spot.moment === "enter" && spot.step.id === draft.steps[0]?.id
      ? draft.starts.map(({ event }) => event)
      : []),
    ...draft.steps.flatMap((step) =>
      step.events
        .filter(
          ({ by, cases }) =>
            by === "event" &&
            // Nothing but time has it done.
            spot.moment !== "during" &&
            (spot.moment === "enter"
              ? cases.some(({ to }) => to === spot.step.id)
              : step.id === spot.step.id),
        )
        .map(({ event }) => event),
    ),
  ]);
  for (const event of events) {
    if (!names.has(event.name) || !isOwn(event.name)) continue;
    // The one that a start waits for is told by what started it.
    const arrives = draft.steps.some((step) => step.events.some((one) => one.event === event.name));
    if (arrives) places.push(arrivedPlace(event));
  }
  const about = events.filter((event) => names.has(event.name)).flatMap((event) => event.about);
  for (const other of new Set(about)) {
    if (other === object) continue;
    const label = texts.eventRecord(objectText(objects, other));
    places.push({ key: `event.${other}`, object: other, label });
  }
  places.push(...originPlaces(draft.starts, events, objects));
  if (person.length > 0) places.push(personPlace(person));
  return places;
}

type Slot = Pick<ServiceField, "type" | "multiple" | "list" | "object" | "choices">;

/** Whoever is in charge can be one of those that a field names. */
const TAKES_ONE = ["member", "team"];

/** Whether a field can have what the other one holds. */
export const suits = (field: Slot, there: Slot): boolean =>
  field.type !== "group" &&
  field.type === there.type &&
  (field.multiple === there.multiple || (field.multiple && TAKES_ONE.includes(field.type))) &&
  field.list === there.list &&
  field.object === there.object &&
  field.choices.map(({ key }) => key).join() === there.choices.map(({ key }) => key).join();

/** Something that a field can be copied from: `record.fields.name`. */
export interface Source {
  key: string;
  label: string;
  /** Name of its place. */
  group: string;
}

export const sourceKey = (place: string, field: string) =>
  `${place}.${field.startsWith("extended.") ? field : `fields.${field}`}`;

export const sourcesOf = (
  field: ServiceField,
  places: Place[],
  /** By type of record. */
  fields: Record<string, ServiceField[]>,
): Source[] =>
  places.flatMap((place) =>
    (place.fields ?? fields[place.object] ?? [])
      .filter((there) => suits(field, there))
      .map((there) => ({
        key: sourceKey(place.key, there.key),
        label: named(there.labels),
        group: place.label,
      })),
  );

/** What the holes of a text can show there: the fields of the records, and the step. */
export function insertablesOf(
  places: Place[],
  fields: Record<string, ServiceField[]>,
  /** `null` outside of the steps of a workflow. */
  moment: WorkflowMoment | null,
  objects: Objects,
): Insertable[] {
  const texts = t.workflows;
  const those = places.flatMap((place) => {
    const group = place.key === FOLLOWED ? objectText(objects, place.object) : place.label;
    return (place.fields ?? fields[place.object] ?? [])
      .filter(({ type }) => type !== "record" && type !== "group")
      .map(({ key, labels, type }) => ({
        key: sourceKey(place.key, key),
        label: named(labels),
        group,
        type,
      }));
  });
  if (moment === null) return those;
  const facts = [
    { key: "step.name", label: texts.texts.step.name, type: "text" as const },
    { key: "step.entered", label: texts.texts.step.entered, type: "date" as const },
    // It has not left it yet.
    ...(moment === "exit"
      ? [{ key: "step.left", label: texts.texts.step.left, type: "date" as const }]
      : []),
  ];
  return [...those, ...facts.map((fact) => ({ ...fact, group: texts.texts.step.itself }))];
}

/** `empty`: nothing is given. A date counted from a field is still a date to people. */
export type Mode = Exclude<PresetFill["mode"], "days_after"> | "empty";

/** Kinds of fields that a fixed value never goes to: another environment may not have it. */
const NEVER_FIXED = ["record", "member", "team", "file", "group"];

/** The single dates that others can be counted from. */
export const datesOf = (
  field: ServiceField,
  places: Place[],
  fields: Record<string, ServiceField[]>,
): Source[] => (field.type === "date" ? sourcesOf({ ...field, multiple: false }, places, fields) : []);

export const linksOf = (field: ServiceField, places: Place[]) =>
  field.type === "record" ? places.filter(({ object }) => object === field.object) : [];

/** Where the value of a field can come from. `current` stays, whatever became of it. */
export function modesOf(
  field: ServiceField,
  places: Place[],
  sources: Source[],
  current: Mode,
  /** Someone of a team can be chosen: what they have already can be counted. */
  shared = false,
): Mode[] {
  const possible: Record<Mode, boolean> = {
    empty: true,
    constant: !NEVER_FIXED.includes(field.type),
    link: linksOf(field, places).length > 0,
    copy: sources.length > 0,
    date: field.type === "date",
    text: field.type === "text" && !field.multiple,
    cases: field.type === "text" && !field.multiple,
    team: field.type === "member" && shared,
  };
  return (["empty", "constant", "text", "cases", "link", "copy", "team", "date"] as const).filter(
    (mode) => possible[mode] || mode === current,
  );
}

/** What a field is given at first when its way is chosen. */
export function firstFill(
  mode: Mode,
  links: Place[],
  sources: Source[],
  /** Id of a team, where someone can be chosen. */
  team = "",
): PresetFill | null {
  switch (mode) {
    case "team":
      return { mode, team, way: "turn", guard: null, most: null, otherwise: null };
    case "empty":
      return null;
    case "constant":
      return { mode, value: null };
    case "link":
      return { mode, source: links[0]?.key ?? "" };
    case "copy":
      return { mode, source: sources[0]?.key ?? "" };
    case "date":
      return { mode, days: 0, since: "entered" };
    case "text":
      return { mode, text: [] };
    case "cases":
      return { mode, cases: [{ guard: "", text: [] }], otherwise: [] };
  }
}

/** Without it, no record could ever be made. */
export function isMissing({ required }: ServiceField, fill: PresetFill | undefined): boolean {
  if (!required) return false;
  if (!fill) return true;
  if (fill.mode === "text") return isBlank(fill.text);
  // Whatever the case.
  if (fill.mode === "cases") return [...fill.cases.map(({ text }) => text), fill.otherwise].some(isBlank);
  if (fill.mode !== "constant") return false;
  const { value } = fill;
  if (typeof value === "string") return !value.trim();
  return value === null || (Array.isArray(value) && value.length === 0);
}

/** Where the records that someone has are counted, when a field goes to one of a team. */
export interface Counted {
  /** Type of the records. */
  object: string;
  /** Their field that names the person. */
  field: string;
}

/** For a field of an action. `null` if it is written in no record. The server tells the same. */
export function countedBy({ service, context }: Pick<DraftAction, "service" | "context">, field: string): Counted | null {
  const { object } = context;
  if (!object) return null;
  if (service === CREATE) return { object, field };
  if (service === ASSIGN) return { object, field: "assigned_user_id" };
  return service === FILL && context.field ? { object, field: context.field } : null;
}

/** With the guard that was just made for it: that of a case of its text, or of what counts. */
export function withGuardIn(fill: PresetFill | undefined, rank: number, guard: string): PresetFill | null {
  if (fill?.mode === "team") return { ...fill, guard };
  if (fill?.mode !== "cases") return null;
  return { ...fill, cases: fill.cases.map((one, place) => (place === rank ? { ...one, guard } : one)) };
}
