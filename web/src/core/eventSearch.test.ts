import { expect, test } from "vitest";
import type { EventObject } from "../api/types/EventObject.ts";
import type { Names } from "../api/types/Names.ts";
import { plain, searched } from "./eventSearch.ts";

const names = (fr: string): Names => ({ fr, en: fr, es: fr, de: fr, it: fr });
const event = (name: string, fr: string) => ({ name, names: names(fr), related: [] });
const object = (name: string, fr: string, events: ReturnType<typeof event>[]): EventObject => ({
  name,
  names: names(fr),
  reacts: true,
  fields: [],
  extended: null,
  events,
});
const OBJECTS = [
  object("account", "Compte", [event("account.created", "Création"), event("account.updated", "Modification")]),
  object("contact", "Contact", [event("contact.created", "Création")]),
];
const found = (search: string) =>
  searched(OBJECTS, plain(search), ({ fr }) => fr).flatMap(({ events }) => events.map(({ name }) => name));

test("events are found by any of their names", () => {
  expect(found("")).toHaveLength(3);
  expect(found("compte")).toEqual(["account.created", "account.updated"]);
  expect(found("CREATION")).toEqual(["account.created", "contact.created"]);
  expect(found("account.upd")).toEqual(["account.updated"]);
  expect(found("facture")).toEqual([]);
});
