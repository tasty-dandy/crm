import { createContext, useContext } from "react";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import { languagesOf } from "../../../core/languages.ts";
import { culture } from "../../../i18n/index.ts";
import type { Property } from "../../../property-grid/index.ts";
import { type Node, rootOf, type Way } from "../tree/paths.ts";
import type { Draft } from "./draft.ts";
import type { Arrangement } from "./queries.ts";
import type { Container, Direction } from "./sections.ts";
import type { Shown } from "../queries.ts";

/** What the grid is about: an element, the widgets that can be added, or a path. */
export type Panel =
  /** `key`: `null` for the whole screen. */
  | { type: "element"; key: string | null }
  | { type: "form"; container: string; choice: Choice | null }
  /** Of a widget that is there, before it is changed. */
  | { type: "path"; key: string; way: Way };

/** One that is set in « Modules », or one that a module supplies. */
export type Choice = { widget: string } | { supplied: string };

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
  /** The same for a new widget, which is then placed in this section. */
  toNewWidget: (container: string, name: string) => void;
  /** The same for the settings of a widget. */
  toWidget: (id: string) => void;
  /** Where a guard made on the way leads back. */
  back: string;
  /** What is wrong with the element that is shown, by path on the server. */
  errors: Record<string, string>;
}

export const EditorContext = createContext<Editor | null>(null);
export const useEditor = () => useContext(EditorContext)!;

export const ownLanguage = (tenant: TenantAccess) => languagesOf(tenant)[0];

export const byName = (a: string, b: string) => a.localeCompare(b, culture);

/** Where paths start: the record of the screen, or every type of record. */
export function rootsOf({ screen, objects }: Pick<Arrangement, "screen" | "objects">): Node[] {
  if (screen.object !== null) {
    const root = rootOf(objects, screen.object, false);
    return root ? [root] : [];
  }
  return objects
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

