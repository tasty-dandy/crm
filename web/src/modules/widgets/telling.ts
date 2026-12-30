/** What the settings of a screen and of its widgets say, as the journal tells them. */
import type { ArrangedScreen } from "../../api/types/ArrangedScreen.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { Section } from "../../api/types/Section.ts";
import type { WidgetComponent } from "../../api/types/WidgetComponent.ts";
import type { WidgetDefinition } from "../../api/types/WidgetDefinition.ts";
import type { WidgetDetail } from "../../api/types/WidgetDetail.ts";
import type { WidgetInformation } from "../../api/types/WidgetInformation.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WidgetPlug } from "../../api/types/WidgetPlug.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";

/** What gives their names to the keys. A key tells itself when its name is not known. */
export interface Names {
  screens: ArrangedScreen[];
  widgets: Pick<WidgetDetail, "key" | "labels">[];
  objects: WidgetObject[];
  components: WidgetComponent[];
  guards: Pick<GuardDetail, "key" | "labels">[];
}

const line = (label: string, value: string) => label + t.common.colon + value;

const nameIn = (known: Pick<WidgetDetail, "key" | "labels">[], key: string) => {
  const found = known.find((one) => one.key === key);
  return found ? named(found.labels) : key;
};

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

export function tellWidget(definition: WidgetDefinition, names: Names): string {
  const { places = {}, guard, sort, limit, opens, steps } = definition;
  // The change does not say whose information it is: that of the object that has it all.
  const wanted = readBy(definition);
  const information: WidgetInformation[] =
    names.objects.find((object) =>
      wanted.every((key) => object.information.some((one) => one.key === key)),
    )?.information ?? [];
  const tell = (plug: WidgetPlug) => {
    if (plug.type === "text") return named(plug.labels);
    if (plug.type === "information") return nameIn(information, plug.key);
    return plug.calculation === "count"
      ? t.arrange.count
      : t.arrange[plug.calculation](nameIn(information, plug.of ?? ""));
  };
  const placeNames = new Map(
    names.components.flatMap((one) => one.places.map((place) => [place.key, place.names] as const)),
  );
  // As in the settings, whatever the order they are kept in.
  const known = [...placeNames.keys()];
  const inOrder = Object.entries(places).toSorted(
    ([a], [b]) => known.indexOf(a) - known.indexOf(b),
  );
  const order = (key: string, descending: boolean) => {
    const kind = information.find((one) => one.key === key)?.kind;
    const orders = t.arrange.orders[kind === "number" || kind === "date" ? kind : "text"];
    return orders[descending ? 1 : 0]!(nameIn(information, key));
  };
  return [
    ...inOrder.map(([key, plugs]) => {
      const place = placeNames.get(key);
      return line(place ? ownName(place) : key, plugs.map(tell).join(", "));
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
  const one = (name: string, details: (string | undefined)[], inside: string[]) => {
    const said = details.filter(Boolean).join(", ");
    return `${name}${said && ` [${said}]`}${inside.length > 0 ? ` (${inside.join(", ")})` : ""}`;
  };
  const when = (guard: string | undefined) => guard && nameIn(names.guards, guard);
  const section = ({ name, width, arrangement, content = [], tabs = [] }: Section): string =>
    one(
      name || t.arrange.unnamed,
      [t.arrange.widths[width], t.arrange.arrangements[arrangement]],
      [
        ...content.map((item) => {
          if (item.type === "section") return section(item);
          const size = t.arrange.sizes[item.size];
          if (item.type === "supplied") return one(suppliedName(item.key), [size], []);
          const hidden = item.hide_when_empty
            ? `${t.arrange.whenEmpty}${t.common.colon}${t.arrange.hideIt}`
            : undefined;
          return one(nameIn(names.widgets, item.widget), [size, when(item.guard), hidden], []);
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
  return [
    ...sections.map(section),
    ...(removed.length > 0 ? [t.arrange.notThere(removed.map(suppliedName).join(", "))] : []),
  ].join(" ; ");
}
