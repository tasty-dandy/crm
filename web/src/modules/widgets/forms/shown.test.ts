import { expect, test } from "vitest";
import type { WidgetColumn } from "../../../api/types/WidgetColumn.ts";
import { rowsFor } from "./shown.ts";

const column = (place: string, kind: WidgetColumn["kind"]): WidgetColumn => ({
  place,
  kind,
  labels: null,
  sort: null,
  list: null,
  choices: [],
});
const text = ({ kind }: WidgetColumn, value: unknown) =>
  value === null || value === undefined ? "" : `${kind} ${String(value)}`;

test("a form gets what goes in its places, and no id", () => {
  const rows = rowsFor(
    ["label", "value", "since", "empty"],
    {
      type: "rows",
      columns: [column("value", "number"), column("label", "list"), column("since", "date")],
      sort: null,
      rows: [
        { id: "0190-secret", values: [12, "north", "2026-12-30"] },
        { id: "0191-secret", values: [null, null, null] },
      ],
      total: 2,
    },
    text,
  );
  expect(rows).toEqual([
    {
      values: { label: "list north", value: 12, since: "2026-12-30", empty: null },
      texts: { label: "list north", value: "number 12", since: "date 2026-12-30", empty: "" },
    },
    {
      values: { label: null, value: null, since: null, empty: null },
      texts: { label: "", value: "", since: "", empty: "" },
    },
  ]);
  expect(JSON.stringify(rows)).not.toContain("secret");
});

test("several values: written together for a text, the first one otherwise", () => {
  const [row] = rowsFor(
    ["label", "value"],
    {
      type: "rows",
      columns: [column("label", "text"), column("value", "number")],
      sort: null,
      rows: [{ id: null, values: [["a", "b"], [3, 4]] }],
      total: 1,
    },
    text,
  );
  expect(row!.values).toEqual({ label: "text a,b", value: 3 });
});
