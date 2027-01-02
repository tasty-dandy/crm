import { createContext, useContext } from "react";
import type { ArrangedScreen } from "../../../api/types/ArrangedScreen.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import { languagesOf } from "../../../core/languages.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { isOwnTarget } from "../../schemas/keys.ts";
import { type Node, rootOf, type Way } from "../tree/paths.ts";
import type { Draft } from "./draft.ts";
import type { Arrangement } from "./queries.ts";
import type { Container, Direction } from "./sections.ts";
import { blockOf, formSuits, isOfProgram, reaches } from "../blocks.ts";
import type { Shown } from "../queries.ts";
import type { GuardPlace, Settings } from "../definition.ts";
import type { PageEditor } from "./pageDraft.ts";
import { REPORTS } from "../address.ts";

/** What the grid is about: an element, the widgets that cannot be added, or a path. */
export type Panel =
  /** `key`: `null` for the whole screen. */
  | { type: "element"; key: string | null }
  | { type: "refused"; container: string }
  /** The page that a new link leads to. */
  | { type: "link"; container: string; page: string | null }
  /** Of a widget that is there, before it is changed. */
  | { type: "path"; key: string; way: Way };

/** One that is set in « Modules », one that a module supplies, or the list of a type of record. */
export type Choice = { widget: string } | { supplied: string } | { list: string };

/** What the grids need to know, and to do. */
export interface Editor {
  data: Arrangement;
  draft: Draft;
  shown: Shown;
  /** In which the company names things, the main one first. */
  languages: Language[];
  language: Language;
  /** Name of the record that is shown. */
  example: string | null;
  panel: Panel;
  setPanel: (panel: Panel) => void;
  select: (key: string | null) => void;
  setDraft: (draft: Draft) => void;
  move: (key: string, container: Container, index: number) => void;
  nudge: (key: string, by: Direction) => void;
  addSection: (container: Container) => void;
  addTab: (section: string) => void;
  /** Asks first when something would leave with it. */
  remove: (key: string) => void;
  /** Goes to the page of a guard, which leads back to this place. */
  toGuard: (path: string, key: string) => void;
  /** The same for a guard of what the widget placed there shows. */
  toWidgetGuard: (path: string, key: string, place: GuardPlace) => void;
  /** What a widget is and shows, wherever it is placed. `key`: that of the widget. */
  setWidget: (key: string, settings: Settings) => void;
  /** The same for a new widget, which is then placed in this section. */
  toNewWidget: (container: string, name: string) => void;
  /** The same for the settings of a widget. */
  toWidget: (id: string) => void;
  /** What is set about a page that the tenant made. */
  page: PageEditor | null;
  /** Where a guard made on the way leads back. */
  back: string;
  /** What is wrong with the element that is shown, by path on the server. */
  errors: Record<string, string>;
}

export const EditorContext = createContext<Editor | null>(null);
export const useEditor = () => useContext(EditorContext)!;

export const ownLanguage = (tenant: TenantAccess) => languagesOf(tenant)[0];

export const byName = (a: string, b: string) => a.localeCompare(b, culture);

/** Key of the module of the tenant that a screen comes with: a page, or that of an object. */
export function homeOf(data: Pick<Arrangement, "modules" | "structure"> & {
  screen: Pick<ArrangedScreen, "module" | "object"> | null;
}): string | null {
  const { module = null, object = null } = data.screen ?? {};
  if (module !== null || !object || isOfProgram(data, object)) return module;
  return blockOf(data.structure, object) ?? null;
}

/** The module that has a screen, of the program or of the tenant. */
export const moduleOf = (
  data: Pick<Arrangement, "modules" | "structure"> & {
    screen: Pick<ArrangedScreen, "module" | "object">;
  },
): string | null =>
  data.screen.module ?? (data.screen.object && blockOf(data.structure, data.screen.object)) ?? null;

/**
 * Whether a screen can show the records of a type. One that comes with a module of the tenant only
 * shows those of this module, and of the ones that it needs.
 */
export function inReach(
  data: Pick<Arrangement, "screen" | "modules" | "structure">,
  object: string,
): boolean {
  const home = homeOf(data);
  return home === null || reaches(data, home, blockOf(data.structure, object) ?? "");
}

/** The other pages of the tenant that a link can lead to. */
export const pagesFrom = (data: Pick<Arrangement, "screen" | "screens" | "modules" | "structure">) => {
  if (data.screen.key === REPORTS) return [];
  const home = homeOf(data);
  return data.screens
    .filter(
      ({ key, module }) =>
        module !== null &&
        key !== data.screen.key &&
        (home === null || reaches(data, home, module)),
    )
    .map(({ key, names }) => ({ value: key, label: named(names) }))
    .toSorted((a, b) => byName(a.label, b.label));
};

/** The types of record that a page can list: those that the tenant made. */
export const listedOn = (
  data: Pick<Arrangement, "screen" | "objects" | "modules" | "structure">,
) =>
  data.screen.module === null
    ? []
    : data.objects
        .filter(({ object }) => isOwnTarget(object) && inReach(data, object))
        .toSorted((a, b) => byName(named(a.names), named(b.names)));

/** The types of record, without the ways to those that a screen cannot show. */
export const objectsOn = (
  data: Pick<Arrangement, "screen" | "objects" | "modules" | "structure">,
) =>
  data.objects.map((one) => ({
    ...one,
    relations: one.relations.filter(({ to }) => inReach(data, to)),
  }));

/** A report is a table: the page of the reports takes nothing else. */
export const goesOn = (screen: Pick<ArrangedScreen, "key"> | null, component: string) =>
  screen?.key !== REPORTS || component === "table";

/**
 * Whether a widget can have a form, on this screen if there is one. On the objects of the program,
 * the page of a module also needs the module of the form.
 */
export function formInReach(
  data: Pick<Arrangement, "modules" | "structure"> & { screen: ArrangedScreen | null },
  component: WidgetComponent,
  object: string,
): boolean {
  if (!goesOn(data.screen, component.key) || !formSuits(data, component, object)) return false;
  const { form } = component;
  const module = homeOf(data);
  if (!form || module === null || !isOfProgram(data, object)) return true;
  return reaches(data, module, form.module);
}

/** The words about a screen: a page that the tenant made shows no record, as that of the reports. */
export const textsOf = ({ screen }: Pick<Arrangement, "screen">) => ({
  ...t.arrange,
  ...(screen.module !== null && t.pages.arrange),
  ...(screen.key === REPORTS && t.reports.arrange),
});

/** Where paths start: the record of the screen, or every type of record. */
export function rootsOf(
  data: Pick<Arrangement, "screen" | "objects" | "modules" | "structure">,
): Node[] {
  const { screen, objects } = data;
  if (screen.object !== null) {
    const root = rootOf(objects, screen.object, false);
    return root ? [root] : [];
  }
  return objects
    .filter(({ object }) => inReach(data, object))
    .flatMap(({ object }) => rootOf(objects, object, true) ?? [])
    .toSorted((a, b) => byName(a.label, b.label));
}

export const wayOf = ({ screen }: Arrangement, { from, path }: PlacedWidget): Way => ({
  from: screen.object ?? from ?? "",
  path,
});

/** What a placed widget has for a path. */
export const startOf = ({ screen }: Arrangement, { from, path }: Way) => ({
  path,
  ...(screen.object === null && { from }),
});

export const objectOf = ({ objects }: Pick<Arrangement, "objects">, { object }: { object: string }) =>
  objects.find((one) => one.object === object);

export const componentOf = ({ components }: Pick<Arrangement, "components">, key: string) =>
  components.find((one) => one.key === key)!;

/** Each problem next to the closest property. The others are told apart. */
export function sorted(errors: Record<string, string>, properties: Property[]) {
  const known = properties.map(({ key }) => key).toSorted((a, b) => b.length - a.length);
  const placed: Record<string, string> = {};
  const others: string[] = [];
  for (const [path, text] of Object.entries(errors)) {
    const key = known.find(
      (one) => path === one || path.startsWith(`${one}.`) || path.startsWith(`${one}[`),
    );
    if (key) placed[key] ??= text;
    else others.push(text);
  }
  return { placed, others };
}

