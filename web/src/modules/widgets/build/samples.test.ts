import { expect, test } from "vitest";
import type { WidgetAccepted } from "../../../api/types/WidgetAccepted.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import { sampleOf, sampleTitle } from "./samples.ts";

const today = new Date(2026, 11, 31);
const component = (key: string, more: Partial<WidgetComponent> = {}): WidgetComponent => ({
  key,
  names: {},
  reading: "many",
  places: [],
  opens: false,
  sorted: null,
  form: null,
  ...more,
});
const place = (key: string, accepts: WidgetAccepted) => ({
  key,
  names: { en: key },
  least: 1,
  most: 1,
  accepts: [accepts],
});

test("every form of the program has an example of its own", () => {
  for (const key of ["number", "details", "list", "table", "bars", "timeline"]) {
    const data = sampleOf(component(key), today);
    if (data.type !== "rows") throw new Error(key);
    expect(data.rows.length, key).toBeGreaterThan(0);
    for (const { values } of data.rows) {
      expect(values, key).toHaveLength(data.columns.length);
      expect(values, key).not.toContain(undefined);
    }
    expect(sampleTitle(component(key)), key).toBeTruthy();
  }
  const button = sampleOf(component("button", { reading: "button" }), today);
  expect(button.type === "button" && button.button?.met).toBe(true);
  expect(sampleTitle(component("button"))).toBeTruthy();
  const steps = sampleOf(component("rail"), today);
  expect(steps.type === "steps" && steps.steps.map(({ state }) => state)).toEqual([
    "done",
    "done",
    "now",
    "later",
  ]);
});

test("a form of a company gets something of the right kind in each place", () => {
  const form = component("funnel", {
    form: { id: "1", module: "sales" },
    places: [
      place("name", { type: "information", kind: "text" }),
      place("total", { type: "calculation" }),
      place("due", { type: "information", kind: "date" }),
      place("late", { type: "information", kind: "boolean" }),
    ],
  });
  const data = sampleOf(form, today);
  if (data.type !== "rows") throw new Error("steps");
  expect(data.columns.map(({ kind }) => kind)).toEqual(["text", "number", "date", "boolean"]);
  expect(data.rows).toHaveLength(3);
  expect(data.rows[0]!.values.slice(1)).toEqual([48_000, "2027-01-07", true]);
});

test("a form of a company that has the key of one of the program keeps its own places", () => {
  const data = sampleOf(
    component("list", {
      form: { id: "1", module: "sales" },
      places: [place("level", { type: "information", kind: "number" })],
    }),
    today,
  );
  expect(data.type === "rows" && data.columns.map((one) => one.place)).toEqual(["level"]);
});
