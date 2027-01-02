/** What the screens say of an automation, with the names of what it uses. */
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import type { AutomationNext } from "../../../api/types/AutomationNext.ts";
import type { AutomationWay } from "../../../api/types/AutomationWay.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ServiceOffer } from "../../../api/types/ServiceOffer.ts";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import type { ServiceField } from "../../../api/types/ServiceField.ts";
import type { WorkflowEvent } from "../../../api/types/WorkflowEvent.ts";
import type { WorkflowRelation } from "../../../api/types/WorkflowRelation.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { CREATE, FILL, FOLLOWED, madeText, objectText, personPlace, type Place, resultPlace, SEND, START, WAIT } from "../actions.ts";
import type { DraftAction, DraftStart } from "../draft.ts";
import { originPlaces } from "../origins.ts";
import type { Sendable } from "../sending.ts";
import { type Known, startText } from "../words.ts";
import type { Spot } from "./draft.ts";
import type { Startable } from "./starting.ts";
import { END, exitOf, leads, type Outcome } from "./graph.ts";

export interface Names {
  boxes: AutomationBox[];
  /** The services that its module can call. */
  offers: ServiceOffer[];
  /** The events of the company, even those out of its reach. */
  sendable: Sendable[];
  /** The automations of the company, even those out of its reach. */
  startable: Startable[];
  objects: WidgetObject[];
  modules: { key: string; labels: Labels }[];
}

/** The same as an action of a workflow, for all that they have in common. */
export const actionOf = ({ key, service, context, find_first, values }: AutomationBox): DraftAction => ({
  id: 0,
  key,
  service,
  context: context as Record<string, string>,
  guard: null,
  ...(find_first && { find_first }),
  values: values as DraftAction["values"],
});

export function serviceName({ offers }: Pick<Names, "offers">, service: string): string {
  const offer = offers.find(({ name }) => name === service);
  return offer ? named(offer.labels) : (t.workflows.services[service] ?? service);
}

/** « Service du module Téléphonie ». */
export function providerText({ offers, modules }: Pick<Names, "offers" | "modules">, service: string) {
  const by = offers.find(({ name }) => name === service)?.module ?? /^m_(.+?)(?:\.rust)?:/.exec(service)?.[1];
  if (!by) return t.automations.byCrm;
  const module = modules.find(({ key }) => key === by);
  return t.automations.byModule(module ? named(module.labels) : by);
}

/** « 2 heures », if it is always the same. */
function waitText({ values }: AutomationBox): string {
  const [amount, unit] = [values.amount, values.unit];
  if (amount?.mode !== "constant" || unit?.mode !== "constant") return t.automations.byCrm;
  const text = t.automations.waits[unit.value as keyof typeof t.automations.waits];
  return typeof amount.value === "number" && text ? text(amount.value) : t.workflows.toChoose;
}

/** Under the name of its service: « Ticket « Appeler le client » ». */
export function detailText(names: Names, box: AutomationBox): string {
  const { service, context } = box;
  if (service === CREATE) return madeText(actionOf(box), names.objects);
  if (service === FILL) {
    const object = names.objects.find((one) => one.object === context.object);
    const field = object?.information.find(({ key }) => key === context.field);
    return t.automations.field(
      objectText(names.objects, context.object),
      field ? named(field.labels) : (context.field ?? t.workflows.toChoose),
    );
  }
  if (service === SEND) {
    const event = names.sendable.find(({ target }) => target === context.event);
    return event ? named(event.labels) : (context.event ?? t.workflows.toChoose);
  }
  if (service === START) {
    const automation = names.startable.find(({ target }) => target === context.automation);
    return automation ? named(automation.labels) : (context.automation ?? t.workflows.toChoose);
  }
  if (service === WAIT) return waitText(box);
  if (context.object) return objectText(names.objects, context.object);
  return providerText(names, service);
}

/** « 2. Envoyer un SMS ». */
export function boxText(names: Names, key: string): string {
  const rank = names.boxes.findIndex((box) => box.key === key);
  const box = names.boxes[rank];
  return box ? t.automations.numbered(rank + 1, serviceName(names, box.service)) : t.workflows.notThere;
}

const nextText = (names: Names, next: AutomationNext | null | undefined) => {
  if (!next) return t.automations.toChoose;
  return next === END ? t.automations.end : boxText(names, next.box);
};

/** « Réussi, 3 fois au plus ». */
export function outcomeText(outcome: Outcome, way: AutomationWay | null): string {
  const texts = t.automations;
  const name = texts.outcomes[outcome];
  if (!way?.limit) return name;
  return way.limit.max ? texts.times(name, way.limit.max) : texts.timesUnset(name);
}

/** « Réussi : 2. Envoyer un SMS ». */
export function wayText(names: Names, outcome: Outcome, way: AutomationWay | null): string {
  const texts = t.automations;
  const name = outcomeText(outcome, way);
  if (!way) return texts.goes(name, texts.nowhere[outcome]);
  const to = boxText(names, way.to);
  return way.limit
    ? texts.goesThen(name, to, exitOf(way) ? boxText(names, exitOf(way)!) : nextText(names, way.limit.exit))
    : texts.goes(name, to);
}

/** « 2. Envoyer un SMS · En erreur, 3 fois au plus », for what the server refuses. */
export function placeText(names: Names, { box: key, outcome }: Spot): string {
  const box = names.boxes.find((one) => one.key === key);
  const name = boxText(names, key);
  return box && outcome ? `${name} · ${outcomeText(outcome, box[outcome])}` : name;
}

/** « Quand : Compte · Création », then « Si « Client » et 1 autre départ ». */
export function startTexts(known: Known, starts: DraftStart[]): [string, string] {
  const texts = t.automations;
  const [first, ...others] = starts;
  if (!first) return [texts.noStartShort, ""];
  const guard = known.guards.find(({ key }) => key === first.guard);
  return [
    texts.when(startText(known, { ...first, guard: null })),
    [
      ...(first.guard ? [texts.if(guard ? named(guard.labels) : first.guard)] : []),
      ...(others.length > 0 ? [texts.others(others.length)] : []),
    ].join(" "),
  ];
}

/** Where a value of a box can come from. The server checks the same. */
export function placesFor(
  names: Names,
  box: AutomationBox,
  object: string,
  relations: WorkflowRelation[],
  starts: DraftStart[],
  events: WorkflowEvent[],
  /** What is known of whoever has it start. */
  person: ServiceField[] = [],
): Place[] {
  const name = objectText(names.objects, object);
  const places: Place[] = [
    { key: FOLLOWED, object, label: t.automations.followed(name) },
    ...relations.map((one) => ({
      key: one.key,
      object: one.object,
      label: t.workflows.eventOf(name, named(one.labels)),
    })),
  ];
  names.boxes.forEach((other, rank) => {
    if (other.key === box.key || !leads(names.boxes, other, box.key)) return;
    const given = resultPlace(other, names.offers, (name) => t.automations.numbered(rank + 1, name));
    if (given) places.push(given);
    const made = other.service === CREATE && other.context.object;
    if (!made) return;
    places.push({
      key: `made.${other.key}`,
      object: made,
      label: t.automations.numbered(rank + 1, madeText(actionOf(other), names.objects)),
    });
  });
  const waited = new Set(starts.map(({ event }) => event));
  const about = events.filter((event) => waited.has(event.name)).flatMap((event) => event.about);
  for (const other of new Set(about)) {
    if (other === object) continue;
    const label = t.workflows.eventRecord(objectText(names.objects, other));
    places.push({ key: `event.${other}`, object: other, label });
  }
  places.push(...originPlaces(starts, events, names.objects));
  if (person.length > 0) places.push(personPlace(person));
  return places;
}
