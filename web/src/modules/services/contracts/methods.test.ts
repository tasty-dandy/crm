import { expect, test } from "vitest";
import type { ExternalMethodRow } from "../../../api/types/ExternalMethodRow.ts";
import { accessOf, matching } from "./methods.ts";

const method = (key: string, summary: string | null): ExternalMethodRow => {
  const [verb, path] = key.split(" ") as [string, string];
  return { key, verb, path, summary, deprecated: false, used_by: [] };
};

test("a method is found by its address and by what it does", () => {
  const all = [
    method("POST /messages", "Envoyer un message"),
    method("GET /messages/{id}", "Lire un message déjà envoyé"),
    method("GET /contacts", null),
  ];
  const found = (search: string) => matching(all, search).map(({ key }) => key);
  expect(found(" ")).toHaveLength(3);
  expect(found("DÉJÀ lire")).toEqual(["GET /messages/{id}"]);
  expect(found("message post")).toEqual(["POST /messages"]);
  expect(found("contacts")).toEqual(["GET /contacts"]);
  expect(found("facture")).toEqual([]);
});

test("the key that a site asks for is told in words", () => {
  expect(accessOf({ place: { place: "bearer" }, optional: false })).toBe("Clé dans l'en-tête Authorization (Bearer)");
  expect(accessOf({ place: { place: "header", name: "X-Key" }, optional: true })).toBe(
    "Clé dans l'en-tête X-Key, facultative",
  );
});
