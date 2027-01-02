import { expect, it } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import { answersOf, askable, firstAnswers, movedAsked, newAsked, propertyOf } from "./asking.ts";

const field = (key: string, type: ServiceField["type"] = "text", required = false): ServiceField => ({
  key,
  labels: { fr: key },
  type,
  required,
  multiple: false,
  choices: [],
  norm: null,
  list: null,
  object: null,
  file: null,
  fields: [],
});
const reason = { key: "reason", labels: { fr: "Motif" }, type: "text", multiple: false } as Field;

it("offers the fields that someone can fill in there", () => {
  const all = [
    field("name"),
    field("main_account_id", "record"),
    field("extended.account", "record"),
    field("specializations.client.code"),
  ];
  expect(askable(all).map(({ key }) => key)).toEqual(["name", "extended.account"]);
});

it("moves a field", () => {
  const asks = ["a", "b", "c"].map((field) => ({ ...newAsked(), field }));
  expect(movedAsked(asks, 2, -1).map(({ field }) => field)).toEqual(["a", "c", "b"]);
  expect(movedAsked(asks, 0, 1).map(({ field }) => field)).toEqual(["b", "a", "c"]);
});

it("asks for a property as the button needs it", () => {
  expect(propertyOf(field("extended.reason", "text", true), [reason])?.required).toBe(true);
  expect(propertyOf(field("name"), [reason])).toBeUndefined();
});

it("sends each field, even empty", () => {
  const asks = [field("extended.reason"), field("name"), field("assigned_user_id", "member")];
  const start = { name: "ACME", "extended.reason": "Délai" };
  const first = firstAnswers({ asks, start }, [reason], []);
  expect(answersOf(asks, first, [reason], [])).toEqual({
    "extended.reason": "Délai",
    name: "ACME",
    assigned_user_id: null,
  });
  const emptied = { ...first, drafts: { reason: "" } };
  expect(answersOf(asks, emptied, [reason], [])["extended.reason"]).toBeNull();
});
