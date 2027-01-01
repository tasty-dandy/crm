import { describe, expect, test } from "vitest";
import type { Service } from "../../api/types/Service.ts";
import {
  definitionOf,
  fieldsIn,
  givenAs,
  keysOf,
  NEW_INPUT,
  resultText,
  settingsOf,
  startedWith,
  takesOneText,
} from "./draft.ts";

const service: Pick<Service, "labels" | "definition"> = {
  labels: { fr: "Trouver une adresse" },
  definition: {
    type: "open_api",
    effect: "reads",
    contract: "m_sales:addresses",
    method: "GET /search",
    object: null,
    inputs: [{ key: "searched_text", labels: { fr: "Texte cherché" } }],
    parameters: '{ "q": $.searched_text, "limit": 5 }',
    body: "",
    keep: '[ { "$source": $.features, "street": $.name } ]',
    reads: [],
    gives: [],
  },
};
const same = ({ labels }: { labels: object }) => labels;

describe("a service while someone sets it", () => {
  test("is what it was when nothing changes", () => {
    expect(definitionOf(settingsOf(service), same)).toEqual(service.definition);
  });

  test("starts with what its method does", () => {
    const chosen = { contract: "m_sales:sms", object: null };
    expect(startedWith({ ...chosen, method: "GET /messages" }).effect).toBe("reads");
    expect(startedWith({ ...chosen, method: "POST /messages" }).effect).toBe("changes");
  });

  test("gets its keys from the names in English, and keeps those that it has", () => {
    const settings = settingsOf(service);
    const added = [
      ...settings.inputs,
      { ...NEW_INPUT, id: 1, labels: { en: "Searched text" } },
      { ...NEW_INPUT, id: 2, labels: { fr: "Ville" } },
    ];
    expect(keysOf(added)).toEqual(["searched_text", "searched_text_2", ""]);
    // To try it, a name can still be missing.
    const tried = definitionOf({ ...settings, inputs: added }, same, "fr");
    expect(tried.inputs[2]).toEqual({ key: "unnamed_2", labels: { fr: "Ville" } });
    expect(tried.inputs[1]!.labels.fr).toBe("searched_text_2");
  });

  test("tells the type, the norm and what is required, and nothing when there is none", () => {
    const labels = { fr: "Téléphone" };
    const inputs = [
      { key: "phone", labels, required: true, norm: "phone" },
      { key: "count", labels, type: "number" as const },
      { key: "text", labels },
    ];
    const settings = settingsOf({ ...service, definition: { ...service.definition, inputs } });
    expect(settings.inputs[0]).toMatchObject({ type: "text", required: true, norm: "phone" });
    expect(definitionOf(settings, same).inputs).toEqual(inputs);
    expect(givenAs("number", "2,5")).toBe(2.5);
    expect(givenAs("boolean", "")).toBeNull();
    expect(givenAs("boolean", "false")).toBe(false);
    expect(givenAs("text", "12")).toBe("12");
  });

  test("fills in a table only when all that it takes is one text", () => {
    const input = { key: "text", labels: { fr: "Texte" } };
    expect(takesOneText({ object: null, inputs: [input] })).toBe(true);
    expect(takesOneText({ object: "m_support:ticket", inputs: [input] })).toBe(false);
    expect(takesOneText({ object: null, inputs: [{ ...input, type: "number" }] })).toBe(false);
    expect(takesOneText({ object: null, inputs: [input, { ...input, key: "other" }] })).toBe(false);
    expect(takesOneText({ object: null, inputs: [] })).toBe(false);
  });

  test("offers nothing for a method without a body, and tells its results in a line", () => {
    expect(fieldsIn([], null)).toEqual([]);
    expect(resultText({ street: "12 quai", none: "", city: "Marseille" })).toBe("12 quai, Marseille");
  });
});
