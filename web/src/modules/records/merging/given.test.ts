import { expect, test } from "vitest";
import type { MergeField } from "../../../api/types/MergeField.ts";
import { choicesOf, given, itemsText, keeping, movedText, staying, taking } from "./given.ts";

const labels = { fr: "Étiquettes" } as unknown as MergeField["labels"];

test("nothing is said of what was not chosen", () => {
  expect(given(choicesOf("a", "b"))).toEqual({ with: "b", kept: "a" });
});

test("a value stays that of its record, whichever record is kept", () => {
  const chosen = taking(choicesOf("a", "b"), "fields.name", "b");
  expect(given(chosen)).toEqual({ with: "b", kept: "a", "fields.name": "other" });
  expect(given(keeping(chosen, "b"))).toEqual({ with: "b", kept: "b", "fields.name": "kept" });
});

test("a value leaves a field that has several, and comes back", () => {
  const field: MergeField = {
    key: "extended.tags",
    labels,
    kept: [],
    other: [],
    side: null,
    values: [
      { key: "0", item: { type: "text", value: "Bar" }, stays: true },
      { key: "1", item: { type: "text", value: "Quai" }, stays: true },
      { key: "2", item: { type: "text", value: "Terrasse" }, stays: false },
    ],
  };
  const less = staying(field, choicesOf("a", "b"), "0");
  expect(given(less)["fields.extended.tags"]).toEqual(["1"]);
  const more = staying(field, choicesOf("a", "b"), "2");
  expect(given(more)["fields.extended.tags"]).toEqual(["0", "1", "2"]);
  // They are numbered from the record that is kept.
  expect(given(keeping(less, "b"))["fields.extended.tags"]).toBeUndefined();
});

test("values are told as people write them", () => {
  expect(itemsText([])).toBe("vide");
  expect(
    itemsText([{ type: "text", value: "Bar" }, { type: "number", value: 12.5 }, { type: "boolean", value: true }]),
  ).toBe("Bar, 12,5, Oui");
});

test("what moves is told in a few words", () => {
  const none = { labels, moved: 0, same: 0, total: null, stopped: 0 };
  expect(movedText({ ...none, moved: 1, same: 1, total: 3 })).toBe(
    "3 au total. 1 en double, à garder une seule fois.",
  );
  expect(movedText({ ...none, moved: 14 })).toBe("Suit la fiche gardée.");
  expect(movedText({ ...none, stopped: 2 })).toBe("2 s'arrêtent.");
});
