import { describe, expect, test } from "vitest";
import type { Service } from "../../api/types/Service.ts";
import {
  definitionOf,
  EMPTY,
  givenAs,
  keysOf,
  NEW_INPUT,
  offered,
  outputFrom,
  pathOf,
  resultText,
  samplesOf,
  settingsOf,
  takesOneText,
  siteOf,
  written,
} from "./draft.ts";

const service: Pick<Service, "labels" | "definition"> = {
  labels: { fr: "Trouver une adresse" },
  definition: {
    effect: "reads",
    several: true,
    inputs: [{ key: "searched_text", labels: { fr: "Texte cherché" } }],
    method: "GET",
    address: "https://api.example.com/search",
    body: "json",
    sent: [
      { place: "query", name: "q", value: { input: "searched_text" } },
      { place: "query", name: "limit", value: { text: "5" } },
    ],
    access: null,
    rows: ["features"],
    outputs: [{ key: "street", labels: { fr: "Rue" }, path: ["properties", "na.me"], example: "" }],
  },
};
const same = ({ labels }: { labels: object }) => labels;

describe("a service while someone sets it", () => {
  test("is what it was when nothing changes", () => {
    const settings = settingsOf(service);
    expect(definitionOf(settings, same)).toEqual(service.definition);
  });

  test("gets its keys from the names in English, and keeps those that it has", () => {
    const settings = settingsOf(service);
    const added = [
      ...settings.inputs,
      { ...NEW_INPUT, id: 1, labels: { en: "Searched text" } },
      { ...NEW_INPUT, id: 2, labels: { fr: "Ville" } },
    ];
    expect(keysOf(added)).toEqual(["searched_text", "searched_text_2", ""]);
    const sent = [{ id: 0, place: "query" as const, name: "c", input: 2, text: "" }];
    // To try it, a name can still be missing.
    const tried = definitionOf({ ...settings, inputs: added, sent }, same, "fr");
    expect(tried.inputs[2]).toEqual({ key: "unnamed_2", labels: { fr: "Ville" } });
    expect(tried.inputs[1]!.labels.fr).toBe("searched_text_2");
    expect(tried.sent[0]!.value).toEqual({ input: "unnamed_2" });
  });

  test("tells the type, the norm and what is required, and nothing when there is none", () => {
    const labels = { fr: "Téléphone" };
    const inputs = [
      { key: "phone", labels, required: true, norm: "phone" },
      { key: "count", labels, type: "number" as const },
      { key: "text", labels },
    ];
    const settings = settingsOf({ ...service, definition: { ...service.definition, inputs, sent: [] } });
    expect(settings.inputs[0]).toMatchObject({ type: "text", required: true, norm: "phone" });
    expect(definitionOf(settings, same).inputs).toEqual(inputs);
    expect(givenAs("number", "2,5")).toBe(2.5);
    expect(givenAs("boolean", "")).toBeNull();
    expect(givenAs("boolean", "false")).toBe(false);
    expect(givenAs("text", "12")).toBe("12");
  });

  test("fills in a table only when all that it takes is one text", () => {
    const input = { key: "text", labels: { fr: "Texte" } };
    expect(takesOneText({ inputs: [input] })).toBe(true);
    expect(takesOneText({ inputs: [{ ...input, type: "number" }] })).toBe(false);
    expect(takesOneText({ inputs: [input, { ...input, key: "other" }] })).toBe(false);
    expect(takesOneText({ inputs: [] })).toBe(false);
  });

  test("keeps what is chosen in an answer, without what came of it", () => {
    const received = [
      { path: ["properties", "postCode"], sample: "13001" },
      { path: ["features", "0", "city_name"], sample: "Marseille" },
    ];
    const trial = { failure: null, example: false, results: [], rows: [], received };
    const first = outputFrom(received[0]!, [], "fr");
    expect(first.labels).toEqual({ en: "Post code", fr: "Post code" });
    expect(first.example).toBe("");
    expect(offered(trial, [first])).toEqual([received[1]]);
    expect(samplesOf(received, [first])).toBe("13001");
    expect(outputFrom(received[1]!, [first], "fr")).toMatchObject({ id: 1, labels: { fr: "City name" } });
  });

  test("tells a path as it is typed", () => {
    expect(pathOf("")).toEqual([]);
    expect(written(pathOf("a."))).toBe("a.");
    expect(definitionOf({ ...EMPTY, rows: pathOf(" a..b.") }, same).rows).toEqual(["a", "b"]);
  });

  test("tells its results and its site", () => {
    expect(resultText({ city: "Marseille", street: "12 quai" }, ["street", "none", "city"])).toBe(
      "12 quai, Marseille",
    );
    expect(siteOf("https://api.example.com/a/b")).toBe("https://api.example.com");
    expect(siteOf("api")).toBeNull();
  });
});
