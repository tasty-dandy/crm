import { expect, test } from "vitest";
import type { Property } from "../../../property-grid/index.ts";
import { missingIn } from "./missing.ts";

const line = { group: "general", required: true } as const;

test("all the texts that must be typed are told at once", () => {
  const properties: Property[] = [
    { ...line, key: "name", label: "Nom", type: "text" },
    { ...line, key: "english", label: "Nom en anglais", type: "text" },
  ];
  expect(missingIn(properties, { name: " ", english: null })).toEqual(["name", "english"]);
  expect(missingIn(properties, { name: "Ville" })).toEqual(["english"]);
  expect(missingIn(properties, { name: "Ville", english: "City" })).toEqual([]);
});

test("what is optional, chosen, or cannot be changed is not missing", () => {
  const properties: Property[] = [
    { ...line, key: "after", label: "Place", type: "choice", choices: [] },
    { ...line, key: "key", label: "Clé", type: "text", readOnly: true },
    { key: "note", group: "general", label: "Note", type: "text" },
  ];
  expect(missingIn(properties, {})).toEqual([]);
});
