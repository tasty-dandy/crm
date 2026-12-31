import { describe, expect, it } from "vitest";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import { textOf } from "../../i18n/messages.ts";
import { definitionOf, draftOf, newStart } from "./draft.ts";
import { guardSubjects, linksTo, originPlaces, originsLeft, refusalOf } from "./origins.ts";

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
    const draft = { labels: {}, multiple: false, starts: [start], steps: [] };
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
