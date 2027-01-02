import { beforeAll, expect, test } from "vitest";
import type { Names as Words } from "../../api/types/Names.ts";
import type { Section } from "../../api/types/Section.ts";
import type { WidgetButton } from "../../api/types/WidgetButton.ts";
import type { WidgetComponent } from "../../api/types/WidgetComponent.ts";
import type { WidgetDetail } from "../../api/types/WidgetDetail.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import { load } from "../../i18n/index.ts";
import {
  emptied,
  problemsOf,
  reshaped,
  same,
  type Settings,
  settingsOf,
  shapeOf,
  waysFor,
  withGuard,
} from "./definition.ts";
import { tellLayout, tellWidget, widgetIn, withArriving } from "./telling.ts";
import type { Node } from "./tree/paths.ts";

beforeAll(() => load("fr-FR", "fr-FR"));

const LOOK = "as_is" as const;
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

test("the button that makes a record stays with what shows several of the company", () => {
  const adds = { labels: { fr: "Nouveau ticket" } };
  expect(reshaped({ adds }, { ...LIST, key: "table" }, KNOWN, true).adds).toEqual(adds);
  expect(reshaped({ adds }, NUMBER, KNOWN, true).adds).toBeUndefined();
  // Its text is about these records.
  expect(emptied({ adds })).toEqual({});
  const mute = { ...PLACED, definition: { ...PLACED.definition, adds: { labels: {} } } };
  expect(problemsOf(mute, LIST, "fr")).toEqual({ "definition.adds.labels.fr": "text" });
  expect(same(mute, PLACED)).toBe(false);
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

test("the places of a form that comes with its widget have their names", () => {
  const known = {
    screens: [],
    widgets: [
      { key: "steps", labels: { fr: "Étapes" }, component: "m_sales:funnel" },
      { key: "size", labels: { fr: "Taille" }, component: "number" },
    ],
    objects: [{ object: "contact", information: KNOWN }],
    components: [
      { key: "number", names: { fr: "Chiffre" }, form: null, places: [{ key: "value", names: { fr: "Valeur" } }] },
      { key: "m_sales:funnel", names: { fr: "Entonnoir" }, form: { id: "1", module: "sales" }, places: [] },
    ],
    guards: [],
  } as never;
  const definition = { places: { value: [{ type: "information", key: "size" }] } };
  const field = (key: string, after: unknown, before: unknown = null) => ({ key, before, after });
  const places = [{ key: "value", labels: { fr: "Montant" }, type: "number", required: true }];
  const tell = (form: object, title: object, fields: object[]) => {
    const names = withArriving(known, [{ object: "form", ...form }] as never);
    const widget = widgetIn({ title, fields } as never, definition as never, names);
    return tellWidget(definition as never, names, widget);
  };
  // Both are new.
  const module = [field("module", "claims"), field("key", "gauge"), field("places", places)];
  const added = { title: { fr: "Jauge" }, old_title: null, fields: module };
  const fields = [field("component", "m_claims:gauge"), field("definition", definition)];
  expect(tell(added, { fr: "Neuf" }, fields)).toBe("Montant : Le size");
  expect(tell(added, { fr: "Neuf" }, [field("component", "number"), fields[1]!])).toBe(
    "Valeur : Le size",
  );
  // Both change: only what differs is told.
  const changed = {
    title: { fr: "Tunnel" },
    old_title: { fr: "Entonnoir" },
    fields: [field("places", places, [])],
  };
  expect(tell(changed, { fr: "Étapes" }, [fields[1]!])).toBe("Montant : Le size");
  expect(tell(changed, { fr: "Taille" }, [fields[1]!])).toBe("Valeur : Le size");

  // So does a property, and the widget itself.
  const property = { action: "added", object: "schema", title: { fr: "Effectif" } };
  const widget = { action: "added", object: "widget", title: { fr: "Neuf" } };
  const all = withArriving(known, [
    { ...property, fields: [field("key", "staff")] },
    { ...widget, fields: [field("key", "new")] },
  ] as never);
  const read = { places: { value: [{ type: "information", key: "extended.staff" }] } };
  expect(tellWidget(read as never, all)).toBe("Valeur : Effectif");
  expect(all.widgets.at(-1)).toMatchObject({ key: "new", labels: { fr: "Neuf" } });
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
  const sections = [{ ...SECTIONS[0]!, labels: { fr: "Chiffres clés" } }];
  expect(tellLayout({ sections, removed: ["owner"] }, names)).toBe(
    "Chiffres clés [Toute la largeur, Depuis le haut] (Contacts [Petit]) ; Retirés : Responsable",
  );
  // What was told before the names had a language.
  const former = [{ ...SECTIONS[0]!, name: "Chiffres" }];
  expect(tellLayout(former, names)).toBe(
    "Chiffres [Toute la largeur, Depuis le haut] (Contacts [Petit])",
  );
  const listed = [
    { ...SECTIONS[0]!, content: [{ type: "list" as const, key: "list", object: "m_sales:deal" }] },
  ];
  const deals = { object: "m_sales:deal", names: { fr: "Opportunités" } };
  expect(tellLayout(listed, { ...(names as object), objects: [deals] } as never)).toBe(
    "Section sans nom [Toute la largeur, Depuis le haut] (La liste « Opportunités »)",
  );
});

const BUTTON: WidgetComponent = { ...LIST, key: "button", reading: "button", places: [], opens: false };

test("a button only keeps what it sends", () => {
  const made = reshaped(
    { places: { title: [{ type: "information", key: "name" }] }, guard: "big" },
    BUTTON,
    KNOWN,
    false,
  );
  expect(made).toEqual({ button: { event: "" } });
  const settings: Settings = { ...settingsOf(PEOPLE), labels: { fr: "Demander" }, definition: made };
  expect(problemsOf(settings, BUTTON, "fr")).toEqual({ "definition.button.event": "event" });
});

test("a button that waits for a guard says why", () => {
  const settings: Settings = {
    ...settingsOf(PEOPLE),
    labels: { fr: "Demander" },
    definition: { button: { event: "m_x.event:asked" } },
  };
  const guarded = withGuard(settings, { type: "button" }, "ready");
  expect(guarded.definition).toEqual({
    button: { event: "m_x.event:asked", guard: "ready", otherwise: {} },
  });
  expect(problemsOf(guarded, BUTTON, "fr")).toEqual({
    "definition.button.otherwise.fr": "text",
  });
  expect(withGuard(guarded, { type: "button" }, null)).toEqual(settings);
});

test("on other records, a button keeps all that reads nothing of them", () => {
  const button: WidgetButton = {
    event: "m_x.event:asked",
    guard: "ready",
    otherwise: { fr: "Il manque une adresse." },
    confirm: true,
    question: [{ hole: { source: "record.fields.name", look: LOOK, otherwise: null } }],
    roles: ["r1"],
    values: {
      note: { mode: "ask" },
      kind: { mode: "constant", value: "new" },
      day: { mode: "copy", source: "record.extended.day" },
      title: { mode: "text", text: [{ hole: { source: "record.fields.name", look: LOOK, otherwise: null } }] },
    },
  };
  expect(emptied({ button }).button).toEqual({
    event: "m_x.event:asked",
    confirm: true,
    question: [],
    roles: ["r1"],
    values: { note: { mode: "ask" }, kind: { mode: "constant", value: "new" } },
  });
});

test("the journal tells what a button sends, when and for whom", () => {
  const told = tellWidget(
    {
      button: {
        event: "m_x.event:asked",
        values: { note: { mode: "ask" } },
        confirm: true,
        roles: ["r1", "r2"],
      },
    },
    { screens: [], widgets: [], objects: [], components: [], guards: [] },
    { component: BUTTON },
  );
  for (const line of [
    "Évènement : asked",
    "Champs demandés : note",
    "Demander « Êtes-vous sûr ? » : ",
    "Qui peut cliquer : 2 rôles",
  ]) {
    expect(told).toContain(line);
  }
});

test("typing words changes nothing of what is asked", () => {
  const typed = (words: string): Settings => ({
    labels: { fr: words },
    component: "number",
    object: "account",
    definition: { places: { detail: [{ type: "text", labels: { fr: words } }] } },
  });
  expect(shapeOf(typed("Clients"))).toEqual(shapeOf(typed("Cl")));
  const counted = typed("Clients");
  counted.definition.places = { detail: [{ type: "calculation", calculation: "count" }] };
  expect(shapeOf(counted)).not.toEqual(shapeOf(typed("Clients")));
});
