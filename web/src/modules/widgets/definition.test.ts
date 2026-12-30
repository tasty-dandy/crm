import { beforeAll, expect, test } from "vitest";
import type { Names as Words } from "../../api/types/Names.ts";
import type { Section } from "../../api/types/Section.ts";
import type { WidgetComponent } from "../../api/types/WidgetComponent.ts";
import type { WidgetDetail } from "../../api/types/WidgetDetail.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import { load } from "../../i18n/index.ts";
import {
  problemsOf,
  reshaped,
  same,
  type Settings,
  settingsOf,
  waysFor,
  withGuard,
} from "./definition.ts";
import { tellLayout, tellWidget } from "./telling.ts";
import type { Node } from "./tree/paths.ts";

beforeAll(() => load("fr-FR", "fr-FR"));

const words = (fr: string): Words => ({ fr, en: fr, es: fr, de: fr, it: fr });

const information = (key: string, kind: WidgetInformation["kind"]): WidgetInformation => ({
  key,
  labels: { fr: `Le ${key}` },
  kind,
  several: false,
  archived: false,
});
const KNOWN = [information("name", "text"), information("size", "number")];

const LIST: WidgetComponent = {
  key: "list",
  names: words("Liste"),
  reading: "many",
  opens: true,
  sorted: null,
    form: null,
  places: [
    {
      key: "title",
      names: words("Titre"),
      least: 1,
      most: 1,
      accepts: [{ type: "information", kind: "text" }],
    },
  ],
};
const NUMBER: WidgetComponent = {
  key: "number",
  names: words("Chiffre"),
  reading: "one",
  opens: false,
  sorted: null,
    form: null,
  places: [
    {
      key: "value",
      names: words("Valeur"),
      least: 1,
      most: 1,
      accepts: [{ type: "information", kind: "number" }, { type: "calculation" }],
    },
  ],
};
const RAIL: WidgetComponent = { ...LIST, key: "rail", reading: "steps", places: [], opens: false };

const PEOPLE: WidgetDetail = {
  id: "1",
  key: "people",
  version: "v1",
  labels: { fr: "Contacts" },
  component: "list",
  object: "contact",
  definition: { places: { title: [{ type: "information", key: "name" }] } },
  used_by: [],
} as unknown as WidgetDetail;

const place = (key: string, widget: string) => ({
  type: "widget" as const,
  key,
  widget,
  path: ["contacts"],
  size: "small" as const,
});
const SECTIONS: Section[] = [
  { key: "main", width: "full", arrangement: "top", content: [place("a", "people")] },
];
const PLACED: Settings = settingsOf(PEOPLE);

test("another form keeps what the places have in common", () => {
  const many = {
    guard: "g",
    limit: 5,
    opens: true,
    places: { title: [{ type: "information" as const, key: "name" }] },
  };
  expect(reshaped(many, { ...LIST, key: "table" }, KNOWN, true)).toEqual(many);
  expect(reshaped(many, NUMBER, KNOWN, true)).toEqual({ guard: "g", places: {} });
  const one = { places: { value: [{ type: "information" as const, key: "size" }] } };
  expect(reshaped(one, NUMBER, KNOWN, false)).toEqual(one);
  // There is no single number to show for several records.
  expect(reshaped(one, NUMBER, KNOWN, true)).toEqual({ places: {} });
});

test("what is missing is told where it is", () => {
  expect(problemsOf(PLACED, LIST, "fr")).toEqual({});
  expect(problemsOf({ ...PLACED, labels: { fr: " " }, definition: {} }, LIST, "fr")).toEqual({
    "labels.fr": "title",
    "definition.places.title": "place",
  });
  const steps = [{ key: "one", labels: {}, guard: "" }];
  const definition = { steps: { type: "guards" as const, in_order: true, steps } };
  expect(problemsOf({ ...PLACED, definition }, RAIL, "fr")).toEqual({
    "definition.steps": "steps",
    "definition.steps.steps[0].labels.fr": "text",
    "definition.steps.steps[0].guard": "step",
  });
});

test("the same settings are the same however they were written", () => {
  const { labels, component, object } = PLACED;
  const definition = { places: PLACED.definition.places!, opens: false, limit: undefined };
  expect(same({ definition, object, component, labels }, PLACED)).toBe(true);
  expect(same({ ...PLACED, labels: { fr: "Personnes" } }, PLACED)).toBe(false);
});

test("a guard goes where it was asked for, and leaves", () => {
  const filtered = withGuard(PLACED, { type: "widget" }, "vip");
  expect(filtered.definition.guard).toBe("vip");
  expect(withGuard(filtered, { type: "widget" }, null)).toEqual(PLACED);

  const steps = ["one", "two"].map((key) => ({ key, labels: { fr: key }, guard: "" }));
  const rail = { ...PLACED, definition: { steps: { type: "guards" as const, in_order: true, steps } } };
  expect(withGuard(rail, { type: "step", step: "two" }, "vip").definition.steps).toMatchObject({
    steps: [{ guard: "" }, { guard: "vip" }],
  });
  // It has no step any more.
  expect(withGuard(PLACED, { type: "step", step: "two" }, "vip")).toEqual(PLACED);
});

test("a widget follows the shortest way that suits it", () => {
  const way = (path: string[], object: string, many: boolean) =>
    ({ path, object, many }) as unknown as Node;
  const main = way(["main_contact"], "contact", false);
  const all = way(["contacts"], "contact", true);
  const far = way(["children", "contacts"], "contact", true);
  const nodes = [way([], "account", false), main, all, far];
  expect(waysFor(PLACED, LIST, nodes)).toEqual([all, far, main]);
  expect(waysFor(PLACED, RAIL, nodes)).toEqual([main]);
  // The number of one record, then the total of several.
  const value = (plug: object) => ({ ...PLACED, definition: { places: { value: [plug] } } }) as Settings;
  expect(waysFor(value({ type: "information", key: "size" }), NUMBER, nodes)).toEqual([main]);
  const count = { type: "calculation", calculation: "count" };
  expect(waysFor(value(count), NUMBER, nodes)[0]).toBe(all);
  expect(waysFor({ ...PLACED, object: "deal" }, LIST, nodes)).toEqual([]);
});

test("the journal says what the settings are", () => {
  const names = {
    screens: [{ key: "account", supplied: [{ key: "owner", names: { fr: "Responsable" } }] }],
    widgets: [PEOPLE],
    objects: [
      { object: "account", information: [information("name", "text")] },
      { object: "contact", information: KNOWN },
    ],
    components: [LIST, NUMBER],
    guards: [{ key: "vip", labels: { fr: "Clients importants" } }],
  } as never;
  const definition = {
    places: { title: [{ type: "information" as const, key: "name" }] },
    guard: "vip",
    sort: { information: "size", descending: true },
    limit: 4,
  };
  expect(tellWidget(definition, names)).toBe(
    "Titre : Le name ; Seulement si : Clients importants ; Tri : Le size, du plus grand au plus petit ; Au plus : 4",
  );
  expect(tellLayout(SECTIONS, names)).toBe(
    "Section sans nom [Toute la largeur, Depuis le haut] (Contacts [Petit])",
  );
  const sections = [{ ...SECTIONS[0]!, name: "Chiffres clés" }];
  expect(tellLayout({ sections, removed: ["owner"] }, names)).toBe(
    "Chiffres clés [Toute la largeur, Depuis le haut] (Contacts [Petit]) ; Retirés : Responsable",
  );
});
