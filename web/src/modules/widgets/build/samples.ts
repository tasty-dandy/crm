/** Made-up data, to see what a form looks like before its widget has an object. */
import type { InformationKind } from "../../../api/types/InformationKind.ts";
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import type { WidgetColumn } from "../../../api/types/WidgetColumn.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetData } from "../../../api/types/WidgetData.ts";
import type { WidgetPlace } from "../../../api/types/WidgetPlace.ts";
import { t } from "../../../i18n/index.ts";

/** Companies that do not exist. */
const COMPANIES = ["Atelier Noma", "Studio Lark", "Maison Belva"];
const AMOUNTS = [48_000, 32_500, 12_800];

/** Every language falls back on English. */
const labelled = (name: string) => ({ en: name });

const column = (place: string, kind: InformationKind, name?: string): WidgetColumn => ({
  place,
  labels: name === undefined ? null : labelled(name),
  kind,
  sort: null,
  list: null,
  choices: [],
});

/** A calendar date, some days from today. */
function dayFrom(today: Date, days: number): string {
  const date = new Date(today.getFullYear(), today.getMonth(), today.getDate() + days);
  const two = (part: number) => String(part).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

const rowsOf = (columns: WidgetColumn[], rows: JsonValue[][]): WidgetData => ({
  type: "rows",
  columns,
  sort: null,
  rows: rows.map((values) => ({ id: null, values })),
  total: rows.length,
});

/** What the widget of the example is called. */
export function sampleTitle({ key }: WidgetComponent): string | undefined {
  return (t.building.example.titles as Record<string, string | undefined>)[key];
}

export function sampleOf(component: WidgetComponent, today = new Date()): WidgetData {
  const { labels, detail, cities, deals, steps, events } = t.building.example;
  const day = (days: number) => dayFrom(today, days);
  switch (component.form ? null : component.key) {
    case "number":
      return rowsOf([column("value", "number"), column("detail", "text")], [[12, detail]]);
    case "details":
      return rowsOf(
        [
          column("information", "text", labels.customer),
          column("information", "text", labels.city),
          column("information", "number", labels.amount),
          column("information", "date", labels.date),
        ],
        [[COMPANIES[0]!, cities[0]!, AMOUNTS[0]!, day(30)]],
      );
    case "list":
      return rowsOf(
        [
          column("title", "text"),
          column("subtitle", "text"),
          column("right", "number"),
          column("tag", "text"),
        ],
        deals.map((deal, index) => [deal, COMPANIES[index]!, AMOUNTS[index]!, steps[index + 1]!]),
      );
    case "table":
      return rowsOf(
        [
          column("columns", "text", labels.customer),
          column("columns", "text", labels.city),
          column("columns", "number", labels.amount),
        ],
        COMPANIES.map((company, index) => [company, cities[index]!, AMOUNTS[index]!]),
      );
    case "bars":
      return rowsOf(
        [column("group", "text"), column("value", "number")],
        AMOUNTS.map((amount, index) => [steps[index]!, amount]),
      );
    case "timeline":
      return rowsOf(
        [column("date", "date"), column("title", "text"), column("detail", "text")],
        events.map((event, index) => [day(-3 - 9 * index), event, COMPANIES[index]!]),
      );
    case "step_times":
      return rowsOf(
        [
          column("step", "text", labels.step),
          column("average", "duration", labels.average),
          column("longest", "duration", labels.longest),
        ],
        [
          [steps[0]!, 2, 6],
          [steps[1]!, 11, 34],
          [steps[2]!, 5, 9],
        ],
      );
    case "rail":
      return {
        type: "steps",
        steps: steps.map((step, index) => ({
          key: String(index),
          labels: labelled(step),
          state: index < 2 ? "done" : index === 2 ? "now" : "later",
        })),
      };
    case "button":
      return {
        type: "button",
        button: {
          action: { key: "sample", names: {}, off: null },
          met: true,
          otherwise: null,
          confirm: false,
          question: null,
          asks: [],
        },
      };
    default:
      return ofPlaces(component, day);
  }
}

/** Of a form that a company wrote: something of the right kind in each of its places. */
function ofPlaces({ places, reading }: WidgetComponent, day: (days: number) => string): WidgetData {
  const kinds = places.map(kindOf);
  const texts = places.filter((_, index) => kinds[index] === "text");
  const { deals, cities, events } = t.building.example;
  const words = [deals, COMPANIES, cities, events];
  const value = (place: WidgetPlace, kind: InformationKind, line: number): JsonValue => {
    if (kind === "number") return AMOUNTS[line]!;
    if (kind === "date") return day(7 * (line + 1));
    if (kind === "boolean") return line % 2 === 0;
    return words[texts.indexOf(place) % words.length]![line]!;
  };
  const lines = reading === "one" ? [0] : [0, 1, 2];
  return rowsOf(
    places.map(({ key, names }, index) => ({ ...column(key, kinds[index]!), labels: names })),
    lines.map((line) => places.map((place, index) => value(place, kinds[index]!, line))),
  );
}

function kindOf({ accepts }: WidgetPlace): InformationKind {
  const [first] = accepts;
  if (first?.type === "calculation") return "number";
  const kind = first?.type === "information" ? first.kind : "text";
  // The others are written as texts: their values are of an object.
  return kind === "number" || kind === "date" || kind === "boolean" ? kind : "text";
}
