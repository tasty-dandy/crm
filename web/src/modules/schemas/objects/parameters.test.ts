import { expect, test } from "vitest";
import type { Parameter } from "../../../api/types/Parameter.ts";
import { isAsked, propertyOf } from "./parameters.ts";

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
  when: [],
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
  const help = { fr: "Tout ce qui se vend." };
  const choices = [
    { value: "sales", names: { fr: "Ventes" }, group: null, help },
    { value: "support", names: { fr: "Support" }, group: { fr: "Services" }, help: null },
  ];
  const asked = parameter({ kind: "choice", choices });
  const shown = {
    type: "choice",
    choices: [
      { value: "sales", label: "Ventes" },
      { value: "support", label: "Support", group: "Services" },
    ],
  };
  expect(propertyOf(asked)).toMatchObject(shown);
  // The one that is chosen tells what it is.
  expect(propertyOf(asked, false, "sales")).toMatchObject({ help: help.fr });
  expect(propertyOf(asked, false, "support")).not.toHaveProperty("help");
  // It cannot be changed, and tells why.
  const off = { reason: "type_in_use" };
  expect(propertyOf({ ...asked, off }, false, "sales")).toMatchObject({
    readOnly: true,
    help: expect.stringContaining("Archivez ce champ"),
  });
  expect(propertyOf({ ...asked, off }, true)).not.toHaveProperty("help");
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

test("a setting is asked when the others say so", () => {
  const day = parameter({
    when: [
      { key: "type", values: ["date"], except: false },
      { key: "minimum.kind", values: ["fixed"], except: false },
    ],
  });
  expect(isAsked(day, { type: "date", "minimum.kind": "fixed" })).toBe(true);
  expect(isAsked(day, { type: "date", "minimum.kind": "none" })).toBe(false);
  expect(isAsked(day, {})).toBe(false);
  expect(isAsked(parameter({}), {})).toBe(true);
  // Any other answer, once there is one.
  const record = parameter({ when: [{ key: "target", values: ["user", "team"], except: true }] });
  expect(isAsked(record, { target: "accounts" })).toBe(true);
  expect(isAsked(record, { target: "user" })).toBe(false);
  expect(isAsked(record, { target: null })).toBe(false);
});
