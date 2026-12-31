/** What a form gets to draw: the rows of its widget, its colours and its language. */
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import type { WidgetColumn } from "../../../api/types/WidgetColumn.ts";
import type { WidgetData } from "../../../api/types/WidgetData.ts";
import type { ValueText } from "../values.ts";

export type Rows = Extract<WidgetData, { type: "rows" }>;

export interface FormRow {
  /** By place: a text as it is shown, a number, a date or a boolean. `null`: not filled. */
  values: Record<string, string | number | boolean | null>;
  /** The same, all written as people read them. */
  texts: Record<string, string>;
}

const PLAIN = ["number", "date", "boolean"];

/** Neither the ids of the records nor what they are: only what goes in the places. */
export function rowsFor(places: string[], { columns, rows }: Rows, text: ValueText): FormRow[] {
  const found = places.map((place) => {
    const index = columns.findIndex((column) => column.place === place);
    return { place, column: columns[index], index };
  });
  const valueOf = (column: WidgetColumn, value: JsonValue | undefined) => {
    if (!PLAIN.includes(column.kind)) return text(column, value) || null;
    const one = Array.isArray(value) ? value[0] : value;
    return (one ?? null) as string | number | boolean | null;
  };
  return rows.map(({ values }) => {
    const row: FormRow = { values: {}, texts: {} };
    for (const { place, column, index } of found) {
      row.values[place] = column ? valueOf(column, values[index]) : null;
      row.texts[place] = column ? text(column, values[index]) : "";
    }
    return row;
  });
}

const COLOURS = {
  primary: "--blue",
  text: "--ink",
  muted: "--muted",
  line: "--line",
  soft: "--blue-soft",
  focus: "--focus",
  success: "--green",
  warning: "--orange",
  purple: "--purple",
  pink: "--pink",
  teal: "--teal",
} as const;

/** The colours of the CRM, by the name that forms know them by. */
export function themeOf(element: Element): Record<string, string> {
  const style = getComputedStyle(element);
  return Object.fromEntries(
    Object.entries(COLOURS).map(([name, from]) => [name, style.getPropertyValue(from).trim()]),
  );
}
