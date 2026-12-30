import { beforeAll, expect, test } from "vitest";
import type { Section } from "../../../api/types/Section.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetInformation } from "../../../api/types/WidgetInformation.ts";
import type { Names as Words } from "../../../api/types/Names.ts";
import { load } from "../../../i18n/index.ts";
import { tellLayout, tellWidget } from "../telling.ts";
import {
  type Draft,
  draftOf,
  inputOf,
  isChanged,
  problemsOf,
  reshaped,
  withGuard,
  withoutUnfinished,
  withWidget,
  type WidgetState,
} from "./draft.ts";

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
const DRAFT: Draft = { version: "l1", sections: SECTIONS, removed: [], widgets: {} };

const fresh: WidgetState = {
  id: null,
  version: "",
  labels: { fr: "Équipe du compte" },
  component: "list",
  object: "contact",
  definition: PEOPLE.definition,
};

test("what a module supplies and nobody placed is there from the start", () => {
  const names = { key: "account", names: { fr: "Fiche" }, object: "account" };
  const supplied = ["a", "b", "c"].map((key) => ({ key, names: { fr: key } }));
  const sections: Section[] = [
    {
      key: "main",
      width: "full",
      arrangement: "top",
      content: [{ type: "supplied", key: "a", size: "small" }],
    },
  ];
  const layout = { id: "1", version: "l1", sections, removed: ["b"] };
  const draft = draftOf(layout as never, { ...names, supplied } as never);
  expect(draft.sections.at(-1)?.content).toEqual([{ type: "supplied", key: "c", size: "small" }]);
  expect(isChanged(draft, draft, [])).toBe(false);
});

test("only what is really different is sent", () => {
  const known = [PEOPLE];
  const touched = withWidget(DRAFT, known, "people", (widget) => widget);
  expect(isChanged(touched, DRAFT, known)).toBe(false);
  expect(inputOf(touched, known, "fr").input.widgets).toEqual([]);

  const renamed = withWidget(DRAFT, known, "people", (widget) => ({
    ...widget,
    labels: { fr: "Personnes" },
  }));
  expect(isChanged(renamed, DRAFT, known)).toBe(true);
  expect(inputOf(renamed, known, "fr").input.widgets).toMatchObject([
    { type: "changed", id: "1", version: "v1", widget: { labels: { fr: "Personnes" } } },
  ]);
});

test("a new widget gets a key from its name, and what places it follows", () => {
  const sections: Section[] = [
    { ...SECTIONS[0]!, content: [place("a", "people"), place("b", "new_1")] },
  ];
  const draft = { ...DRAFT, sections, widgets: { new_1: fresh } };
  const { input, keys } = inputOf(draft, [PEOPLE], "fr");
  expect(keys).toEqual(["new_1"]);
  expect(input.widgets).toMatchObject([{ type: "new", widget: { key: "equipe_du_compte" } }]);
  expect(input.sections[0]?.content?.[1]).toMatchObject({ widget: "equipe_du_compte" });
  // What someone goes on arranging does not change.
  expect(draft.sections[0]?.content?.[1]).toMatchObject({ widget: "new_1" });
});

test("a link to a tab that is gone is not sent", () => {
  const steps = [{ key: "one", labels: { fr: "Un" }, guard: "g" }];
  const rail: WidgetState = {
    ...fresh,
    component: "rail",
    definition: { steps: { type: "guards", in_order: true, steps } },
  };
  const tabbed: Section = {
    key: "t",
    width: "full",
    arrangement: "tabs",
    tabs: [{ key: "first", labels: { fr: "Un" }, sections: [] }],
  };
  const linked = (tabs: Record<string, string>) => {
    const main = { ...SECTIONS[0]!, content: [{ ...place("a", "new_1"), tabs }] };
    const draft = { ...DRAFT, sections: [main, tabbed], widgets: { new_1: rail } };
    const item = inputOf(draft, [], "fr").input.sections[0]!.content![0]!;
    return "tabs" in item ? item.tabs : undefined;
  };
  expect(linked({ one: "first", gone: "first" })).toEqual({ one: "first" });
  expect(linked({ one: "gone" })).toBeUndefined();
});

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
  expect(problemsOf(fresh, LIST, "fr")).toEqual({});
  expect(problemsOf({ ...fresh, labels: { fr: " " }, definition: {} }, LIST, "fr")).toEqual({
    "labels.fr": "title",
    "definition.places.title": "place",
  });
  const steps = [{ key: "one", labels: {}, guard: "" }];
  const definition = { steps: { type: "guards" as const, in_order: true, steps } };
  expect(problemsOf({ ...fresh, definition }, RAIL, "fr")).toEqual({
    "definition.steps": "steps",
    "definition.steps.steps[0].labels.fr": "text",
    "definition.steps.steps[0].guard": "step",
  });
});

test("a guard goes where it was asked for, and leaves", () => {
  const known = [PEOPLE];
  const shown = withGuard(DRAFT, known, "a", { type: "element" }, "vip");
  expect(shown.sections[0]?.content?.[0]).toMatchObject({ guard: "vip" });
  expect(withGuard(shown, known, "a", { type: "element" }, null).sections).toEqual(SECTIONS);

  const filtered = withGuard(DRAFT, known, "a", { type: "widget" }, "vip");
  expect(filtered.widgets.people?.definition.guard).toBe("vip");
  const back = withGuard(filtered, known, "a", { type: "widget" }, null);
  expect(isChanged(back, DRAFT, known)).toBe(false);

  // Someone removed the widget meanwhile.
  expect(withGuard(DRAFT, known, "gone", { type: "widget" }, "vip")).toEqual(DRAFT);
});

test("a new widget that nobody finished goes with its place", () => {
  const widgets = { new_1: { ...fresh, definition: {} }, new_2: fresh };
  const left = withoutUnfinished({ ...DRAFT, widgets }, [LIST], "fr");
  expect(Object.keys(left.widgets)).toEqual(["new_2"]);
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
