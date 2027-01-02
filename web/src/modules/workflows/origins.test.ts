import { describe, expect, it } from "vitest";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import { textOf } from "../../i18n/messages.ts";
import { definitionOf, draftOf, newStart } from "./draft.ts";
import {
  arrivingSubjects,
  findingOf,
  firstAim,
  guardSubjects,
  linksTo,
  originPlaces,
  originsLeft,
  refusalOf,
  sourceOf,
} from "./origins.ts";
import { isLike } from "./search.ts";
import { sendsIt } from "./sending.ts";

const relation = (key: string, to: string, many: boolean, fr: string, archived = false) => ({
  key,
  to,
  many,
  archived,
  labels: { fr },
});
const type = (object: string, fr: string, relations: WidgetObject["relations"]): WidgetObject => ({
  object,
  one: { fr },
  names: { fr },
  information: [],
  relations,
  told_apart: false,
});
const objects = [
  type("account", "compte", [relation("parent", "account", false, "Compte parent")]),
  type("contact", "contact", [
    relation("accounts", "account", true, "Comptes"),
    relation("extended.main", "account", false, "Compte principal"),
    relation("extended.old", "account", false, "Ancien compte", true),
  ]),
  type("m_x:deal", "opportunité", []),
];
const requested: WorkflowEvent = {
  name: "event.requested",
  of: "m_x.event",
  object: { fr: "Ventes" },
  labels: { fr: "Installation demandée" },
  module: "x",
  about: [],
  fields: [],
};
const start = { ...newStart([]), event: requested.name };

describe("the record that follows the workflow", () => {
  it("is found by a link, a single one first", () => {
    const links = linksTo(objects, "contact", "account");
    expect(links.map(({ key }) => key)).toEqual(["record.extended.main", "record.accounts"]);
    expect(originsLeft(objects, start, "account")).toEqual(["contact"]);
    const named = { follows: { contact: "record.extended.main" } };
    expect(originsLeft(objects, named, "account")).toEqual([]);
  });

  it("never comes from a link that may lead to several", () => {
    const links = linksTo(objects, "contact", "account");
    expect(refusalOf(links, "record.extended.main")).toBeNull();
    const refused = refusalOf(links, "record.accounts");
    expect(textOf(refused!)).toContain("« Compte principal »");
    const alone = refusalOf(links.slice(1), "record.accounts");
    expect(textOf(alone!)).toContain("un champ « Lien » vers une seule fiche");
  });

  it("is kept in the settings, only when there is something to say", () => {
    const draft = { labels: {}, multiple: false, starts: [start], steps: [], places: {} };
    expect(definitionOf(draft).starts[0]).not.toHaveProperty("follows");
    const follows = { contact: "record.extended.main" };
    const definition = definitionOf({ ...draft, starts: [{ ...start, follows }] });
    expect(definition.starts[0]?.follows).toEqual(follows);
    expect(draftOf({ labels: {}, definition }).starts[0]?.follows).toEqual(follows);
  });
});

describe("what stays known of the event", () => {
  const starts = [{ ...start, follows: { contact: "record.extended.main" } }];

  it("is who sent it and what it says", () => {
    const places = originPlaces(starts, [requested], objects);
    expect(places.map(({ key, object }) => [key, object])).toEqual([
      ["origin.contact", "contact"],
      ["started.requested", "m_x.event:requested"],
    ]);
    const standard = { ...newStart([]), event: "account.created" };
    expect(originPlaces([standard], [requested], objects)).toEqual([]);
  });

  it("can have guards, besides the record itself", () => {
    const own = [{ ...start, follows: { account: "record.parent" } }];
    const subjects = guardSubjects(own, [requested], objects, "account");
    expect(subjects.map(({ object }) => object)).toEqual(["m_x.event:requested"]);
  });
});

describe("the record that an event has advance", () => {
  const ofCrm = (of: string, about = [of]): WorkflowEvent => ({
    ...requested,
    name: `${of}.updated`,
    of,
    module: null,
    about,
  });

  it("is the one that the event is about, or the one that this one leads to", () => {
    expect(findingOf(ofCrm("account"), objects, "account")).toEqual({ by: "itself" });
    expect(findingOf(ofCrm("address", ["account"]), objects, "account")).toEqual({ by: "itself" });
    const contact = ofCrm("contact");
    expect(findingOf(contact, objects, "account")).toEqual({ by: "link", from: "contact" });
    expect(firstAim(contact, objects, "account").follows).toEqual({ contact: "record.extended.main" });
    // It leads nowhere.
    expect(findingOf(ofCrm("m_x:deal"), objects, "account")).toBeNull();
    expect(findingOf(requested, objects, "account")).toEqual({ by: "sender" });
    expect(firstAim(requested, objects, "account")).toEqual({ follows: {}, matches: null });
  });

  it("is kept in the settings, the same for all the cases", () => {
    const follows = { contact: "record.extended.main" };
    const way = { button: null, guard: null, otherwise: null, to: "done" };
    const matches = { field: "extended.number", to: "extended.number" };
    const transitions = [
      { ...way, event: "contact.updated", follows, guard: "vip" },
      { ...way, event: "contact.updated", follows },
      { ...way, event: requested.name, matches },
      { ...way, event: "account.updated" },
    ];
    const step = { key: "waiting", labels: { fr: "En attente" }, fields: [], actions: [], transitions };
    const done = { ...step, key: "done", transitions: [] };
    const definition = { multiple: false, starts: [], steps: [step, done] };
    const draft = draftOf({ labels: {}, definition });
    const events = draft.steps[0]!.events;
    expect(events.map(({ cases }) => cases.length)).toEqual([2, 1, 1]);
    expect(events.map(sourceOf)).toEqual(["contact", undefined, undefined]);
    expect(definitionOf(draft)).toEqual(definition);
    expect(sendsIt(draft, requested.name)).toBe(false);
  });

  it("can be looked at by a guard with what arrives, rather than with what started it", () => {
    const starts = [
      { object: "contact", label: "Celui du départ" },
      { object: "m_x:deal", label: "Autre" },
    ];
    const arriving = { by: "event" as const, event: requested.name, follows: { contact: "record.x" } };
    const subjects = arrivingSubjects(arriving, starts, [requested], objects, "account");
    expect(subjects.map(({ object }) => object)).toEqual(["contact", "m_x.event:requested", "m_x:deal"]);
    expect(subjects[0]!.label).toBe("Contact d'où vient l'évènement");
  });

  it("is looked for without accents, word by word", () => {
    expect(isLike("Ventes · Pièce reçue", "recue pie")).toBe(true);
    expect(isLike("Ventes · Pièce reçue", "")).toBe(true);
    expect(isLike("Ventes · Pièce reçue", "facture")).toBe(false);
  });
});
