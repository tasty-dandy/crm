import { expect, test } from "vitest";
import { piecesOf } from "./marks.ts";
import { opening } from "./opening.ts";
import { pagesAround, recordsOf, screensOf } from "./pages.ts";
import { findScreens, type Screen, screensIn, whereIs } from "./places.ts";
import type { MenuItem, ScreenModule } from "../module.ts";

const screen = (label: string, inside?: string): Screen => ({
  path: label,
  label,
  icon: "gear",
  color: "teal",
  ...(inside && { inside }),
});
const SCREENS = [
  screen("Comptes"),
  screen("Réglages"),
  screen("Rôles", "Réglages"),
  screen("Équipes", "Réglages"),
];
const names = (screens: Screen[]) => screens.map(({ label }) => label);

test("a screen is found by its name and by where it is", () => {
  const find = (text: string) => {
    const { first, last } = findScreens(SCREENS, text);
    return [names(first), names(last)];
  };
  expect(find("rol")).toEqual([["Rôles"], []]);
  expect(find("REGLAGES")).toEqual([["Réglages"], ["Rôles", "Équipes"]]);
  expect(find("equipes  reglages")).toEqual([[], ["Équipes"]]);
  expect(find("mptes")).toEqual([[], ["Comptes"]]);
  expect(find("  ")).toEqual([[], []]);
  expect(whereIs(SCREENS[2]!)).toBe("Réglages › Rôles");
  expect(whereIs(SCREENS[0]!)).toBe("Comptes");
});

test("a title of the menu is no screen, but what is under it is", () => {
  const item = (label: string, title = false): MenuItem => ({ ...screen(label), title });
  const branches = [
    { item: item("Ventes", true), inside: [item("Devis")] },
    { item: item("Comptes"), inside: [item("Contacts")] },
  ];
  expect(screensIn(branches).map(whereIs)).toEqual([
    "Ventes › Devis",
    "Comptes",
    "Comptes › Contacts",
  ]);
});

test("the pages go from the first screens to the last ones, through the records", () => {
  const found = { first: ["a", "b"], last: ["y", "z"] };
  expect(recordsOf(0, 2)).toEqual({ skip: 0, take: 8 });
  expect(recordsOf(1, 2)).toEqual({ skip: 8, take: 10 });
  expect(recordsOf(0, 12)).toEqual({ skip: 0, take: 0 });
  expect(recordsOf(1, 12)).toEqual({ skip: 0, take: 8 });
  expect(screensOf(0, found, 3)).toEqual({ before: ["a", "b"], after: ["y", "z"] });
  // Nothing comes after records that are not there yet.
  expect(screensOf(0, found, null)).toEqual({ before: ["a", "b"], after: [] });
  expect(screensOf(0, found, 7)).toEqual({ before: ["a", "b"], after: ["y"] });
  expect(screensOf(1, found, 7)).toEqual({ before: [], after: ["z"] });
  expect(screensOf(0, found, 20)).toEqual({ before: ["a", "b"], after: [] });
});

test("a few pages around the one shown", () => {
  expect(pagesAround(0, 3)).toEqual([0, 1, 2]);
  expect(pagesAround(0, 9)).toEqual([0, 1, 2, 3, 4]);
  expect(pagesAround(5, 9)).toEqual([3, 4, 5, 6, 7]);
  expect(pagesAround(8, 9)).toEqual([4, 5, 6, 7, 8]);
  expect(pagesAround(0, 0)).toEqual([]);
});

test("the words that were typed stand out", () => {
  const marked = (text: string, typed: string) =>
    piecesOf(text, typed)
      .map((piece) => (piece.marked ? `[${piece.text}]` : piece.text))
      .join("");
  expect(marked("Claire Morél", "morel cla")).toBe("[Cla]ire [Morél]");
  expect(marked("claire.morel@exemple.fr", "MOREL")).toBe("claire.[morel]@exemple.fr");
  expect(marked("06 12 34 56 78", "0612")).toBe("[06 12] 34 56 78");
  expect(marked("06 12 34 56 78", "06 12")).toBe("[06] [12] 34 56 78");
  expect(marked("Anna", "a")).toBe("[A]nn[a]");
  expect(marked("Dupont", "morel")).toBe("Dupont");
  expect(marked("", "morel")).toBe("");
});

test("the page of a record is known by its address", () => {
  const id = "01a2d68b-b380-732f-b347-6359b4d6a575";
  const modules: ScreenModule[] = [
    {
      menu: () => [],
      routes: [],
      objects: {
        account: { icon: "building", color: "blue", path: (one) => `comptes/${one}`, list: "comptes" },
        // A setting is no record.
        role: { icon: "key", color: "blue", path: (one) => `reglages/roles/${one}` },
      },
    },
  ];
  expect(opening(`comptes/${id}`, modules)).toEqual({ object: "account", id });
  expect(opening(`comptes/${id}/modifier`, modules)).toBeNull();
  expect(opening("comptes/nouveau", modules)).toBeNull();
  expect(opening(`reglages/roles/${id}`, modules)).toBeNull();
});
