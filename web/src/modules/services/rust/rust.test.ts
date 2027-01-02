import { expect, it } from "vitest";
import type { RustChange } from "../../../api/types/RustChange.ts";
import type { RustField } from "../../../api/types/RustField.ts";
import { changeText, givenTo, isTyped, lacking, shownValue } from "./values.ts";

const field = (key: string, type: RustField["type"], required = false): RustField => ({
  key,
  labels: { fr: key },
  type,
  required,
  choices: type === "choice" ? [{ key: "gold", labels: { fr: "Or" } }] : [],
});

it("gives a service what was typed, and nothing for what was not", () => {
  const inputs = [
    field("quantity", "number", true),
    field("price", "amount", true),
    field("urgent", "yes_no"),
    field("day", "date"),
  ];
  const typed = { quantity: "1 200,5", price: "dix", urgent: "false", day: " " };
  // What is not a number goes as it is: the server says what it thinks of it.
  expect(givenTo(inputs, typed)).toEqual({ quantity: 1200.5, price: "dix", urgent: false });
  expect(lacking(inputs, { quantity: " " }).map(({ key }) => key)).toEqual(["quantity", "price"]);
});

it("shows what it answers as people write it", () => {
  const shown = (type: RustField["type"], value: string) =>
    shownValue(field("one", type), value).replace(/\s/g, " ");
  expect(shown("amount", "432")).toBe("432,00");
  expect(shown("number", "12345678901234567.25")).toBe("12 345 678 901 234 567,25");
  expect(shown("percentage", "10")).toBe("10 %");
  expect(shown("yes_no", "true")).toBe("Oui");
  expect(shown("choice", "gold")).toBe("Or");
  expect(shown("text", "432")).toBe("432");
});

it("says what another version changes", () => {
  const told = (more: Partial<RustChange>) =>
    changeText({
      side: "input",
      what: "added",
      key: "country",
      labels: { fr: "Pays" },
      required: false,
      choices: [],
      used_by: [],
      completes: [],
      ...more,
    } as RustChange);
  expect(told({})).toBe("Il reçoit aussi « Pays », facultatif");
  expect(told({ side: "output", what: "removed" })).toBe("Il ne rend plus « Pays »");
  expect(told({ what: "now_required" })).toBe("« Pays » devient obligatoire");
});

it("fills in a table when one text is enough for it", () => {
  const [text, quantity] = [field("text", "text"), field("quantity", "number")];
  expect(isTyped([text, quantity])).toBe(true);
  expect(isTyped([{ ...text, required: true }, quantity])).toBe(true);
  expect(isTyped([text, { ...quantity, required: true }])).toBe(false);
  expect(isTyped([text, field("other", "text")])).toBe(false);
});
