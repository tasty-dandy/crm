/** What the settings of a screen and of its widgets say, as the journal tells them. */
import type { ArrangedScreen } from "../../api/types/ArrangedScreen.ts";
import type { FormPlace } from "../../api/types/FormPlace.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { InformationKind } from "../../api/types/InformationKind.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Section } from "../../api/types/Section.ts";
import type { SuppliedBlock } from "../../api/types/SuppliedBlock.ts";
import type { Field } from "../../api/types/Field.ts";
import type { SettingChange } from "../../api/types/SettingChange.ts";
import type { Title } from "../../api/types/Title.ts";
import type { WidgetButton } from "../../api/types/WidgetButton.ts";
import type { WidgetComponent } from "../../api/types/WidgetComponent.ts";
import type { WidgetDefinition } from "../../api/types/WidgetDefinition.ts";
import type { WidgetDetail } from "../../api/types/WidgetDetail.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WidgetPlug } from "../../api/types/WidgetPlug.ts";
import type { Changed } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { outline } from "../workflows/texts.ts";
import { ordersOf } from "./definition.ts";

/** What gives their names to the keys. A key tells itself when its name is not known. */
export interface Names {
  screens: ArrangedScreen[];
  widgets: Pick<WidgetDetail, "key" | "labels" | "component" | "object">[];
  objects: WidgetObject[];
  components: (Pick<WidgetComponent, "key" | "names" | "form"> & {
    places: Pick<WidgetComponent["places"][number], "key" | "names">[];
  })[];
  guards: Pick<GuardDetail, "key" | "labels">[];
  /** The properties of a table, by its full name. */
  fields?: (target: string) => Pick<Field, "key" | "labels">[];
  /** Properties that come with what is told: no object has them yet. */
  arriving?: Pick<WidgetInformation, "key" | "labels">[];
}

const line = (label: string, value: string) => label + t.common.colon + value;

const nameIn = (known: Pick<WidgetDetail, "key" | "labels">[], key: string) => {
  const found = known.find((one) => one.key === key);
  return found ? named(found.labels) : key;
};

const sameName = (labels: Labels, title: Title | null) =>
  title !== null && typeof title !== "string" && named(labels) === named(title);

/** What a change says of a column. */
const valueIn = ({ fields }: Changed, key: string) => {
  const field = fields.find((one) => one.key === key);
  return field?.after ?? field?.before;
};

/**
 * The names, with those of the forms, of the widgets and of the properties that come with some
 * changes of the settings: nothing else tells them until these are here.
 */
export function withArriving(names: Names, changes: SettingChange[]): Names {
  const forms = changes.flatMap((change) => {
    const { object, title, old_title } = change;
    if (object !== "form" || !title || typeof title === "string") return [];
    const valueOf = (key: string) => valueIn(change, key);
    const [module, key] = [valueOf("module"), valueOf("key")];
    // One that changed only has what differs.
    const before = names.components.find(
      (one) => one.form && sameName(one.names, old_title ?? title),
    );
    const component = module && key ? `m_${String(module)}:${String(key)}` : before?.key;
    if (!component) return [];
    const places = valueOf("places") as unknown as FormPlace[] | undefined;
    return {
      key: component,
      names: title,
      form: before?.form ?? null,
      places: places?.map((one) => ({ key: one.key, names: one.labels })) ?? before?.places ?? [],
    };
  });
  const others = names.components.filter(({ key }) => forms.every((one) => one.key !== key));
  const added = (type: string) =>
    changes.flatMap((change) => {
      const { action, object, title } = change;
      const key = valueIn(change, "key");
      if (action !== "added" || object !== type) return [];
      if (!title || typeof title === "string" || typeof key !== "string") return [];
      const [component, about] = ["component", "object"].map((one) => valueIn(change, one));
      return { key, labels: title, component: String(component), object: String(about) };
    });
  return {
    ...names,
    components: [...forms, ...others],
    widgets: [...names.widgets, ...added("widget")],
    arriving: added("schema").map(({ key, labels }) => ({ key: `extended.${key}`, labels })),
  };
}

/** The form and the type of record that a widget has, or had, with this definition. */
export function widgetIn(
  { title, old_title, fields }: Changed,
  value: JsonValue,
  names: Names,
): { component?: Names["components"][number]; object?: WidgetObject } {
  const before = fields.some((one) => one.key === "definition" && one.before === value);
  // What stays the same is not told.
  const same = names.widgets.filter(({ labels }) => sameName(labels, old_title ?? title));
  const keyOf = (key: "component" | "object") => {
    const changed = fields.find((one) => one.key === key);
    if (changed) return before ? changed.before : changed.after;
    return same.length === 1 ? same[0]![key] : null;
  };
  const component = names.components.find(({ key }) => key === keyOf("component"));
  const object = names.objects.find((one) => one.object === keyOf("object"));
  return { ...(component && { component }), ...(object && { object }) };
}

/** The information that a widget reads, by key. */
function readBy({ places, sort, steps }: WidgetDefinition): string[] {
  const plugs = Object.values(places ?? {})
    .flat()
    .flatMap((plug) =>
      plug.type === "information" ? plug.key : plug.type === "calculation" ? (plug.of ?? []) : [],
    );
  return [
    ...plugs,
    ...(sort ? [sort.information] : []),
    ...(steps?.type === "choice" ? [steps.information] : []),
  ];
}

/** « Évènement : installation_requested ; Demander « Êtes-vous sûr ? » : Demander … ? ». */
function tellButton(
  { event, values = {}, guard, otherwise, confirm, question = [] }: WidgetButton,
  { guards }: Names,
): string[] {
  const texts = t.buttons;
  const asked = Object.entries(values).filter(([, { mode }]) => mode === "ask");
  return [
    line(texts.event, event.slice(event.indexOf(":") + 1)),
    ...(asked.length > 0 ? [line(texts.asks, asked.map(([key]) => key).join(", "))] : []),
    ...(guard ? [line(texts.condition, nameIn(guards, guard))] : []),
    ...(otherwise ? [line(texts.otherwise, named(otherwise))] : []),
    ...(confirm ? [line(texts.confirm, outline(question) || t.common.yes)] : []),
  ];
}

export function tellWidget(
  definition: WidgetDefinition,
  names: Names,
  /** Its form and its type of record, when they are known. */
  { component, object }: ReturnType<typeof widgetIn> = {},
): string {
  const { places = {}, guard, sort, limit, opens, adds, steps, button } = definition;
  // Nothing always says whose information it is: then, that of the object that has it all.
  const wanted = readBy(definition);
  const found =
    object ??
    names.objects.find((one) =>
      wanted.every((key) => one.information.some((known) => known.key === key)),
    );
  const information: (Pick<WidgetInformation, "key" | "labels"> & { kind?: InformationKind })[] = [
    ...(found?.information ?? []),
    ...(names.arriving ?? []),
  ];
  const tell = (plug: WidgetPlug) => {
    if (plug.type === "text") return named(plug.labels);
    if (plug.type === "information") return nameIn(information, plug.key);
    return plug.calculation === "count"
      ? t.arrange.count
      : t.arrange[plug.calculation](nameIn(information, plug.of ?? ""));
  };
  const placeNames = new Map(
    (component ? [component] : names.components).flatMap((one) => one.places.map((place) => [place.key, place.names] as const)),
  );
  // As in the settings, whatever the order they are kept in.
  const known = [...placeNames.keys()];
  const inOrder = Object.entries(places).toSorted(
    ([a], [b]) => known.indexOf(a) - known.indexOf(b),
  );
  const order = (key: string, descending: boolean) => {
    const kind = information.find((one) => one.key === key)?.kind;
    return `${nameIn(information, key)}, ${ordersOf(kind)[descending ? 1 : 0]}`;
  };
  return [
    ...inOrder.map(([key, plugs]) => {
      const place = placeNames.get(key);
      return line(place ? named(place) : key, plugs.map(tell).join(", "));
    }),
    ...(steps?.type === "choice"
      ? [line(t.arrange.steps, t.arrange.valuesOf(nameIn(information, steps.information)))]
      : []),
    ...(steps?.type === "guards"
      ? [
          line(
            t.arrange.steps,
            steps.steps
              .map((step) => `${named(step.labels)} (${nameIn(names.guards, step.guard)})`)
              .join(", "),
          ),
          line(t.arrange.inOrder, steps.in_order ? t.common.yes : t.common.no),
        ]
      : []),
    ...(guard ? [line(t.arrange.onlyIf, nameIn(names.guards, guard))] : []),
    ...(sort ? [line(t.arrange.sort, order(sort.information, sort.descending))] : []),
    ...(limit ? [line(t.arrange.limit, number(limit))] : []),
    ...(opens ? [line(t.arrange.onClick, t.arrange.openRecord)] : []),
    ...(adds ? [line(t.arrange.adds, named(adds.labels))] : []),
    ...(button ? tellButton(button, names) : []),
  ].join(" ; ");
}

/** « Chiffres clés [Moitié, Depuis la gauche] (Contacts [Petit], Effectif [Petit]) ». */
export function tellLayout(
  /** Only the sections when nothing was removed: `Kept` on the server. */
  kept: Section[] | { sections: Section[]; removed: string[] },
  names: Names,
): string {
  const { sections, removed } = Array.isArray(kept) ? { sections: kept, removed: [] } : kept;
  const supplied = names.screens.flatMap((screen) => screen.supplied);
  const suppliedName = (key: string) => {
    const found = supplied.find((one) => one.key === key);
    return found ? named(found.names) : key;
  };
  /** « Champs : Secteur, Effectif ». */
  const tellFields = ({ key, fields = [] }: SuppliedBlock) => {
    const target = supplied.find((one) => one.key === key)?.fields;
    const all = names.fields?.(target ?? "") ?? [];
    const told = fields.map((field) => {
      const found = all.find((one) => one.key === field);
      return found ? named(found.labels) : field;
    });
    return `${t.arrange.fields}${t.common.colon}${told.join(", ") || t.arrange.nothing}`;
  };
  const one = (name: string, details: (string | undefined)[], inside: string[]) => {
    const said = details.filter(Boolean).join(", ");
    return `${name}${said && ` [${said}]`}${inside.length > 0 ? ` (${inside.join(", ")})` : ""}`;
  };
  const when = (guard: string | undefined) => guard && nameIn(names.guards, guard);
  /** `name`: before the names had a language. */
  const section = (told: Section & { name?: string }): string => {
    const { labels = {}, name, width, arrangement, content = [], tabs = [] } = told;
    return one(
      named(labels) || name || t.arrange.unnamed,
      [t.arrange.widths[width], t.arrange.arrangements[arrangement]],
      [
        ...content.map((item) => {
          if (item.type === "section") return section(item);
          if (item.type === "link") {
            const page = names.screens.find(({ key }) => key === item.page);
            const name = page ? named(page.names) : item.page;
            return one(t.pages.linkedTo(name), [item.labels && named(item.labels)], []);
          }
          if (item.type === "list") {
            const listed = names.objects.find(({ object }) => object === item.object);
            return one(t.pages.listOf(listed ? named(listed.names) : item.object), [], []);
          }
          const size = t.arrange.sizes[item.size];
          if (item.type === "supplied") {
            const title = item.labels && t.arrange.quoted(named(item.labels));
            const details = [title, size, when(item.guard), item.fields && tellFields(item)];
            return one(suppliedName(item.key), details, []);
          }
          const hidden = item.hide_when_empty
            ? `${t.arrange.whenEmpty}${t.common.colon}${t.arrange.hideIt}`
            : undefined;
          return one(nameIn(names.widgets, item.widget), [
            size,
            item.awaited ? t.arrange.ifAwaited : undefined,
            when(item.guard),
            hidden,
            item.roles && `${t.arrange.seenBy}${t.common.colon}${t.buttons.roles(item.roles.length)}`,
            item.add_guard && `${t.arrange.addIf}${t.common.colon}${when(item.add_guard)}`,
          ], []);
        }),
        ...tabs.map((tab) =>
          one(
            `${t.arrange.tab} ${t.arrange.quoted(named(tab.labels))}`,
            [when(tab.guard)],
            tab.sections.map(section),
          ),
        ),
      ],
    );
  };
  return [
    ...sections.map(section),
    ...(removed.length > 0 ? [t.arrange.notThere(removed.map(suppliedName).join(", "))] : []),
  ].join(" ; ");
}
