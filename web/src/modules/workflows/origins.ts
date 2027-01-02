/** Which record follows a workflow, when an event of the company starts it. */
import type { Labels } from "../../api/types/Labels.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WorkflowsReason } from "../../api/types/WorkflowsReason.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import type { GuardSubject } from "../guards/GuardChoice.tsx";
import { FOLLOWED, objectText, type Place } from "./actions.ts";
import type { DraftEvent, DraftStart } from "./draft.ts";

const OWN = "event.";

/** One that the company made: it can be sent from any record, or from none. */
export const isOwn = (event: string) => event.startsWith(OWN);

/** The name of its fields among the settings: guards about it have it as their object. */
export const targetOf = ({ of, name }: Pick<WorkflowEvent, "of" | "name">) =>
  `${of}:${name.slice(OWN.length)}`;

/** A link from the record that sends the event. */
export interface Link {
  /** As the server knows it: `record.parent`. */
  key: string;
  labels: Labels;
  /** It can lead to several records: none of them could be chosen. */
  many: boolean;
}

type Related = Pick<WidgetObject, "object" | "relations">[];

/** Those that lead from a type of record to the one that follows the workflow, the best first. */
export const linksTo = (objects: Related, from: string, to: string): Link[] =>
  (objects.find(({ object }) => object === from)?.relations ?? [])
    .filter((relation) => relation.to === to && !relation.archived)
    .map(({ key, labels, many }) => ({ key: `${FOLLOWED}.${key}`, labels, many }))
    .toSorted((a, b) => Number(a.many) - Number(b.many));

/** The other types of records that lead there, and that a start does not name yet. */
export const originsLeft = (objects: Related, { follows }: Pick<DraftStart, "follows">, to: string) =>
  objects
    .map(({ object }) => object)
    .filter((from) => from !== to && !(from in follows) && linksTo(objects, from, to).length > 0);

/** Why a link cannot be chosen, as the server would say it. */
export function refusalOf(links: Link[], chosen: string): WorkflowsReason | null {
  const link = links.find(({ key }) => key === chosen);
  if (!link?.many) return null;
  const instead = links.filter(({ many }) => !many).map(({ labels }) => labels);
  return { reason: "follows_several", link: link.labels, instead };
}

/** How an event finds the record that advances. */
export type Finding =
  /** It is about it. */
  | { by: "itself" }
  /** The record that it is about leads to it. */
  | { by: "link"; from: string }
  /** The company made it: the record that sends it leads to it, or what it says does. */
  | { by: "sender" };

/** `null` when nothing leads from this event to such a record. */
export function findingOf(
  event: Pick<WorkflowEvent, "of" | "about" | "module">,
  objects: Related,
  object: string,
): Finding | null {
  if (event.module !== null) return { by: "sender" };
  if (event.about.includes(object)) return { by: "itself" };
  const links = linksTo(objects, event.of, object);
  return links.some(({ many }) => !many) ? { by: "link", from: event.of } : null;
}

/** What is set first for an event that was just chosen: the best of its links. */
export function firstAim(
  event: WorkflowEvent | undefined,
  objects: Related,
  object: string,
): Pick<DraftEvent, "follows" | "matches"> {
  const found = event && findingOf(event, objects, object);
  const best = found?.by === "link" && linksTo(objects, found.from, object)[0];
  return { follows: best && found.by === "link" ? { [found.from]: best.key } : {}, matches: null };
}

/** The type of the record that an event of the CRM comes from, if it is not the one that advances. */
export const sourceOf = ({ event, follows }: Pick<DraftEvent, "event" | "follows">) =>
  isOwn(event) ? undefined : Object.keys(follows)[0];

const ownStarts = (starts: DraftStart[], events: WorkflowEvent[]) =>
  starts.flatMap(({ event, follows }) => {
    const found = isOwn(event) && events.find(({ name }) => name === event);
    return found ? [{ event: found, follows }] : [];
  });

/** What an event of the company says, for what it has done as it arrives. */
export const arrivedPlace = (event: WorkflowEvent): Place => ({
  key: `arrived.${event.name.slice(OWN.length)}`,
  object: targetOf(event),
  label: t.workflows.origins.arrived(named(event.labels)),
  fields: event.fields,
});

/** What stays known of the event all along the workflow: who sent it, and what it says. */
export function originPlaces(
  starts: DraftStart[],
  events: WorkflowEvent[],
  objects: Parameters<typeof objectText>[0],
): Place[] {
  const ours = ownStarts(starts, events);
  const senders = new Set(ours.flatMap(({ follows }) => Object.keys(follows)));
  const sent = new Map(ours.map(({ event }) => [event.name, event]));
  return [
    ...[...senders].map((object) => ({
      key: `origin.${object}`,
      object,
      label: t.workflows.origins.sender(objectText(objects, object)),
    })),
    ...[...sent.values()].map((event) => ({
      key: `started.${event.name.slice(OWN.length)}`,
      object: targetOf(event),
      label: t.workflows.origins.click(named(event.labels)),
      fields: event.fields,
    })),
  ];
}

/** What a guard can be about there, besides the record that follows the workflow. */
export const guardSubjects = (
  starts: DraftStart[],
  events: WorkflowEvent[],
  objects: Parameters<typeof objectText>[0],
  followed: string,
): GuardSubject[] =>
  originPlaces(starts, events, objects)
    .filter(({ object }) => object !== followed)
    .map(({ object, label }) => ({ object, label }));

/** The same at a step: what arrives there is known too, rather than what started it. */
export function arrivingSubjects(
  happening: Pick<DraftEvent, "by" | "event" | "follows">,
  starts: GuardSubject[],
  events: WorkflowEvent[],
  objects: Parameters<typeof objectText>[0],
  followed: string,
): GuardSubject[] {
  if (happening.by !== "event") return starts;
  const texts = t.workflows.arriving;
  const event = isOwn(happening.event) && events.find(({ name }) => name === happening.event);
  const senders = Object.keys(happening.follows).filter((object) => object !== followed);
  const arriving = [
    ...senders.map((object) => ({ object, label: texts.source(objectText(objects, object)) })),
    ...(event ? [{ object: targetOf(event), label: texts.event(named(event.labels)) }] : []),
  ];
  const known = new Set(arriving.map(({ object }) => object));
  return [...arriving, ...starts.filter(({ object }) => !known.has(object))];
}
