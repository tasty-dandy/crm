import { beforeAll, expect, test } from "vitest";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { load } from "../../../i18n/index.ts";
import { childrenOf, keyOf, matchIn, nodesOf, reached, rootOf, search, told } from "./paths.ts";

beforeAll(() => load("fr-FR", "fr-FR"));

const relation = (key: string, name: string, to: string, many: boolean) => ({
  key,
  labels: { fr: name },
  to,
  many,
});
const object = (name: string, one: string, relations: WidgetObject["relations"]) => ({
  object: name,
  one: { fr: one },
  names: { fr: `${one}s` },
  information: [],
  relations,
});
const objects: WidgetObject[] = [
  object("account", "Compte", [
    relation("parent", "Groupe", "account", false),
    relation("contacts", "Contacts", "contact", true),
    // Of a module that this person does not see.
    relation("orders", "Commandes", "order", true),
  ]),
  object("contact", "Contact", [relation("accounts", "Comptes", "account", true)]),
];
const account = () => rootOf(objects, "account", false)!;

test("a relation tells what it leads to when its name does not", () => {
  expect(childrenOf(objects, account()).map(({ label, many }) => [label, many])).toEqual([
    ["Groupe · Compte", false],
    ["Contacts", true],
  ]);
});

test("a path stops after three relations, even when they go round", () => {
  const all = reached(objects, [account()]);
  expect(Math.max(...all.map(({ path }) => path.length))).toBe(3);
  expect(new Set(all.map(keyOf)).size).toBe(all.length);
});

test("a path is told, and several stay several", () => {
  const nodes = nodesOf(objects, { from: "account", path: ["contacts", "accounts", "parent"] }, false)!;
  expect(told(nodes)).toBe("Compte › Contacts › Comptes › Groupe · Compte");
  expect(nodes.at(-1)!.many).toBe(true);
  expect(nodesOf(objects, { from: "account", path: ["orders"] }, false)).toBeNull();
  expect(rootOf(objects, "account", true)).toMatchObject({ label: "Comptes", many: true });
});

test("the search goes through closed branches", () => {
  const found = search(objects, [account()], "contàct").map(keyOf);
  expect(found[0]).toBe("account/contacts");
  expect(found).toContain("account/parent/contacts");
  expect(search(objects, [account()], "commande")).toEqual([]);
  expect(search(objects, [account()], " ")).toEqual([]);
});

test("what matches is found whatever the accents", () => {
  expect(matchIn("Pièce Élan", "elan")).toEqual([6, 10]);
  expect(matchIn("Pièce", "ece")).toEqual([2, 5]);
  expect(matchIn("Pièce", "x")).toBeNull();
});
