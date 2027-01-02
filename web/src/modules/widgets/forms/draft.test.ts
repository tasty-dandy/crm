import { expect, test } from "vitest";
import type { WidgetInformation } from "../../../api/types/WidgetInformation.ts";
import { type DraftPlace, fileOf, filesOf, isCode, placesOf, plugsFor, settingsOf } from "./draft.ts";

const place = (id: number, key: string | null, en?: string): DraftPlace => ({
  id,
  key,
  labels: en === undefined ? {} : { en },
  type: "text",
  required: true,
});

test("a new place gets a key from its name in English, that no other one has", () => {
  const places = [place(0, "label", "Name"), place(1, null, "Label"), place(2, null, "2nd value")];
  expect(placesOf(places).map(({ key }) => key)).toEqual(["label", "label_2", "m_2nd_value"]);
  expect(placesOf([place(0, null)])[0]!.key).toBe("");
});

test("the code is the file named after the form, whatever its key becomes", () => {
  const names = { fr: "", en: "", es: "", de: "", it: "" };
  const settings = settingsOf({
    id: "1",
    module: "sales",
    key: "funnel",
    labels: { fr: "Entonnoir" },
    places: [],
    rights: [],
    services: [],
    fingerprint: "",
    version: "",
    files: { "funnel.ts": "main", "scale.js": "scale" },
    used_by: [],
    actions: [
      { key: "update", names, off: null },
      { key: "delete", names, off: null },
    ],
  });
  expect(settings).toMatchObject({ main: "main", others: { "scale.js": "scale" } });
  expect(filesOf("steps", settings)).toEqual({ "steps.ts": "main", "scale.js": "scale" });
});

const information = (key: string, kind: WidgetInformation["kind"], archived = false) => ({
  key,
  kind,
  archived,
  several: false,
  labels: {},
});

test("each place is tried with something that suits it", () => {
  const places = [
    { ...place(0, "label"), key: "label" },
    { ...place(1, "detail"), key: "detail", required: false },
    { ...place(2, "value"), key: "value", type: "number" as const },
  ];
  const all = [
    information("old", "text", true),
    information("name", "text"),
    information("city", "list"),
    information("size", "number"),
  ];
  const keys = (chosen: Record<string, string>) =>
    Object.entries(plugsFor(places, all, chosen)).map(([one, [plug]]) => [
      one,
      plug!.type === "information" && plug!.key,
    ]);
  expect(keys({})).toEqual([["label", "name"], ["detail", "city"], ["value", "size"]]);
  expect(keys({ label: "city", detail: "", value: "name" })).toEqual([
    ["label", "city"],
    ["value", "size"],
  ]);
  expect(plugsFor(places, [], {})).toEqual({});
});

test("only code goes in a form", () => {
  expect(["a.ts", "d3.min.js", "x.mjs"].every(isCode)).toBe(true);
  expect(["a.json", "ts", "a.tsx"].some(isCode)).toBe(false);
  expect(fileOf("files.d3.min.js")).toBe("d3.min.js");
  expect(fileOf("places[0].key")).toBeNull();
});
