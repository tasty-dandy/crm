import { expect, test } from "vitest";
import { choicesOf, emptyRow, filledRows, rowsOf } from "./choices.ts";

test("existing choices keep their value, new ones take a free one", () => {
  const rows = [
    // Renamed since.
    ...rowsOf([{ value: "Web", labels: { fr: "Internet", en: "Internet" } }]),
    { ...emptyRow(), labels: { fr: " Web " } },
    { ...emptyRow(), labels: { fr: "Salon", en: "Fair" } },
    { ...emptyRow(), labels: { fr: "", en: "Phone" } },
  ];
  expect(choicesOf(rows, "fr").map(({ value }) => value)).toEqual([
    "Web",
    "Web 2",
    "Salon",
    // Its missing name is refused by the server.
    "Phone",
  ]);
});

test("rows left empty are not sent, unless the choice existed", () => {
  const [existing] = rowsOf([{ value: "Web", labels: { fr: "" } }]);
  const rows = [existing!, emptyRow(), { ...emptyRow(), labels: { fr: " " } }];
  expect(filledRows(rows)).toEqual([existing]);
});
