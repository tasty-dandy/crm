import { expect, test } from "vitest";
import type { Parameter } from "../../../api/types/Parameter.ts";
import { propertyOf } from "./parameters.ts";

const parameter = (changes: Partial<Parameter>): Parameter => ({
  key: "labels.fr",
  names: { fr: "Nom", en: "Name" },
  group: "general",
  kind: "text",
  read_only: false,
  required: false,
  help: null,
  detail: [],
  choices: [],
  off: null,
  ...changes,
});

test("a text to type", () => {
  const help = { fr: "Sert à créer la clé." };
  const line = { key: "labels.fr", group: "general", label: "Nom", type: "text" };
  const asked = parameter({ required: true, help });
  const told = { ...line, readOnly: false, required: true, help: help.fr };
  expect(propertyOf(asked)).toEqual(told);
  // Nothing tells what to do when nothing can be done.
  expect(propertyOf(asked, true)).toEqual({ ...line, readOnly: true, required: true });
  // It is not told in this language.
  expect(propertyOf(parameter({ help: { de: "Hilfe" } }))).not.toHaveProperty("help");
  expect(propertyOf(parameter({ kind: "long_text" }))).toMatchObject({ multiline: true });
});

test("a choice", () => {
  const choices = [{ value: "sales", names: { fr: "Ventes" } }];
  const asked = parameter({ kind: "choice", choices });
  const shown = { type: "choice", choices: [{ value: "sales", label: "Ventes" }] };
  expect(propertyOf(asked)).toMatchObject(shown);
});

test("a box that cannot be ticked tells why", () => {
  const box = parameter({ kind: "check", detail: [{ fr: "Comptes" }, { fr: "Contacts" }] });
  const line = { type: "check", detail: "Comptes, Contacts" };
  expect(propertyOf(box)).toMatchObject(line);
  expect(propertyOf(box)).not.toHaveProperty("disabled");
  const off = { reason: "of_another_module" };
  expect(propertyOf({ ...box, off })).toMatchObject({
    ...line,
    disabled: true,
    help: expect.stringContaining("autre module"),
  });
});
