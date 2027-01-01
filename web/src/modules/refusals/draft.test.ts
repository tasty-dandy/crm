import { expect, test } from "vitest";
import { changed, NEW, valuesOf, withOne } from "./draft.ts";

test("the name and the message are typed apart", () => {
  const draft = changed(changed(NEW, "labels.fr", "Client bloqué"), "message.fr", "Bloqué.");
  expect(draft.labels).toEqual({ fr: "Client bloqué" });
  expect(draft.message).toEqual({ fr: "Bloqué." });
  expect(valuesOf(draft)).toEqual({
    "labels.fr": "Client bloqué",
    "message.fr": "Bloqué.",
    action: null,
    guard: null,
  });
});

test("another action has no fields yet", () => {
  const draft = { ...NEW, action: "edit", fields: withOne([], "status", true) };
  expect(changed(draft, "action", "archive")).toMatchObject({ action: "archive", fields: [] });
  expect(withOne(["status", "name"], "status", false)).toEqual(["name"]);
});
