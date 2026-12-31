/**
 * The sections of a screen while someone arranges it. Everything in them has a key that nothing
 * else has: a section, a tab, a placed widget, and what a module supplies. Nothing here changes
 * what it is given.
 */
import type { Labels } from "../../../api/types/Labels.ts";
import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { Section } from "../../../api/types/Section.ts";
import type { SectionArrangement } from "../../../api/types/SectionArrangement.ts";
import type { SectionItem } from "../../../api/types/SectionItem.ts";
import type { SectionTab } from "../../../api/types/SectionTab.ts";

/** The same on the server: `check.rs`. */
export const MAX_LEVELS = 4;

export type Supplied = Extract<SectionItem, { type: "supplied" }>;
/** To a page that the tenant made. */
export type Linking = Extract<SectionItem, { type: "link" }>;

/** All the records of a type. */
export type Listing = Extract<SectionItem, { type: "list" }>;

/** Key of the section or of the tab around. `null` for the screen itself. */
export type Container = string | null;

export type Element =
  | { type: "section"; section: Section }
  | { type: "tab"; tab: SectionTab }
  | { type: "widget"; placed: PlacedWidget }
  | { type: "supplied"; supplied: Supplied }
  | { type: "link"; link: Linking }
  | { type: "list"; list: Listing };

export interface Found {
  element: Element;
  within: Container;
  /** Among the `count` elements of what is around. */
  index: number;
  count: number;
  /** Of the section, or of the one around. */
  level: number;
  /** Keys of all that is around, the closest one last. */
  around: string[];
}

/** Every element, from top to bottom, each one before what it holds. */
export function each(sections: Section[], visit: (key: string, found: Found) => void) {
  const all = (list: Section[], within: Container, level: number, around: string[]) =>
    list.forEach((section, index) =>
      one(section, { within, index, count: list.length, level, around }),
    );
  const one = (section: Section, place: Omit<Found, "element">) => {
    visit(section.key, { ...place, element: { type: "section", section } });
    const { level } = place;
    const around = [...place.around, section.key];
    const items = section.content ?? [];
    items.forEach((item, index) => {
      const here = { within: section.key, index, count: items.length, around };
      if (item.type === "section") one(item, { ...here, level: level + 1 });
      else {
        const element: Element =
          item.type === "widget"
            ? { type: "widget", placed: item }
            : item.type === "link"
              ? { type: "link", link: item }
              : item.type === "list"
                ? { type: "list", list: item }
                : { type: "supplied", supplied: item };
        visit(item.key, { ...here, level, element });
      }
    });
    const tabs = section.tabs ?? [];
    tabs.forEach((tab, index) => {
      const here = { within: section.key, index, count: tabs.length, level, around };
      visit(tab.key, { ...here, element: { type: "tab", tab } });
      all(tab.sections, tab.key, level + 1, [...around, tab.key]);
    });
  };
  all(sections, null, 1, []);
}

export function find(sections: Section[], key: string | null): Found | null {
  let result: Found | null = null;
  if (key !== null) {
    each(sections, (one, found) => {
      if (one === key) result = found;
    });
  }
  return result;
}

/** All the widgets, wherever they are. */
export function placedIn(sections: Section[]): PlacedWidget[] {
  const placed: PlacedWidget[] = [];
  each(sections, (_, { element }) => {
    if (element.type === "widget") placed.push(element.placed);
  });
  return placed;
}

export function suppliedIn(sections: Section[]): string[] {
  const keys: string[] = [];
  each(sections, (key, { element }) => {
    if (element.type === "supplied") keys.push(key);
  });
  return keys;
}

/** A key that nothing has on the screen. */
export function freeKey(sections: Section[], base: string): string {
  const taken = new Set<string>();
  each(sections, (key) => taken.add(key));
  let key = base;
  for (let n = 2; taken.has(key); n++) key = `${base}_${n}`;
  return key;
}

/** Works on a copy. */
function changed(sections: Section[], change: (copy: Section[]) => void): Section[] {
  const copy = structuredClone(sections);
  change(copy);
  return copy;
}

/** Changes a single element. */
export const edit = (sections: Section[], key: string, change: (element: Element) => void) =>
  changed(sections, (copy) => {
    const found = find(copy, key);
    if (found) change(found.element);
  });

/** What a container holds, that can be changed. */
function listIn(sections: Section[], container: Container): (Section | SectionItem)[] | null {
  if (container === null) return sections;
  const element = find(sections, container)?.element;
  if (element?.type === "tab") return element.tab.sections;
  if (element?.type === "section") return (element.section.content ??= []);
  return null;
}

function bare(section: Section & { type?: "section" }): Section {
  const { type: _, ...own } = section;
  return own;
}

/** Only what is in a section tells what it is. */
function put(sections: Section[], container: Container, index: number, element: Element) {
  const list = listIn(sections, container);
  if (!list) return;
  const inSection =
    container !== null && find(sections, container)?.element.type === "section";
  if (element.type === "section") {
    const section = bare(element.section);
    list.splice(index, 0, inSection ? { type: "section", ...section } : section);
  } else if (inSection && element.type === "widget") {
    list.splice(index, 0, { ...element.placed, type: "widget" });
  } else if (inSection && element.type === "supplied") {
    list.splice(index, 0, element.supplied);
  } else if (inSection && element.type === "link") {
    list.splice(index, 0, element.link);
  } else if (inSection && element.type === "list") {
    list.splice(index, 0, element.list);
  }
}

function take(sections: Section[], key: string): Element | null {
  const found = find(sections, key);
  if (!found) return null;
  if (found.element.type === "tab") {
    const around = find(sections, found.within)?.element;
    if (around?.type === "section") around.section.tabs?.splice(found.index, 1);
  } else {
    listIn(sections, found.within)?.splice(found.index, 1);
  }
  return found.element;
}

/** At the end of a container by default. */
export const insert = (
  sections: Section[],
  container: Container,
  element: Element,
  index = Number.POSITIVE_INFINITY,
) => changed(sections, (copy) => put(copy, container, index, element));

/** With all that it holds. */
export const remove = (sections: Section[], key: string) =>
  changed(sections, (copy) => void take(copy, key));

/** `index`: among what the container holds without this element. */
export const move = (sections: Section[], key: string, container: Container, index: number) =>
  changed(sections, (copy) => {
    if (!canGo(sections, key, container)) return;
    const element = take(copy, key);
    if (element) put(copy, container, index, element);
  });

/** How many levels of sections there are, itself included. */
function heightOf(section: Section): number {
  const inside = [
    ...(section.content ?? []).filter((item) => item.type === "section"),
    ...(section.tabs ?? []).flatMap((tab) => tab.sections),
  ];
  return 1 + Math.max(0, ...inside.map(heightOf));
}

/** Level of the sections directly in a container. */
function levelIn(sections: Section[], container: Container): number {
  return container === null ? 1 : (find(sections, container)?.level ?? MAX_LEVELS) + 1;
}

/** Whether one more section can be there. */
export const canAddSection = (sections: Section[], container: Container) =>
  levelIn(sections, container) <= MAX_LEVELS;

/** Whether an element can be in a container: never in itself, nor too deep. */
export function canGo(sections: Section[], key: string, container: Container): boolean {
  const element = find(sections, key)?.element;
  const target = find(sections, container);
  if (!element || element.type === "tab" || (container !== null && !target)) return false;
  // What has tabs only holds them.
  const holds = target?.element;
  if (holds && holds.type !== "section" && holds.type !== "tab") return false;
  if (holds?.type === "section" && holds.section.arrangement === "tabs") return false;
  if (element.type !== "section") return holds?.type === "section";
  if (container === key || target?.around.includes(key)) return false;
  return levelIn(sections, container) + heightOf(element.section) - 1 <= MAX_LEVELS;
}

/** The containers where an element can go, from top to bottom. */
export function placesFor(sections: Section[], key: string): Container[] {
  const places: Container[] = canGo(sections, key, null) ? [null] : [];
  each(sections, (one) => {
    if (canGo(sections, key, one)) places.push(one);
  });
  return places;
}

export type Direction = -1 | 1;

/**
 * One place up or down. At the end of what is around, an element leaves it, and a widget goes on to
 * the next section. `null` when there is nowhere to go.
 */
export function nudge(sections: Section[], key: string, by: Direction): Section[] | null {
  const found = find(sections, key);
  if (!found) return null;
  const { element, within, index, count } = found;
  const next = index + by;
  if (element.type === "tab") {
    if (next < 0 || next >= count) return null;
    return changed(sections, (copy) => {
      const around = find(copy, within)?.element;
      const tab = take(copy, key);
      if (around?.type === "section" && tab?.type === "tab") {
        around.section.tabs?.splice(next, 0, tab.tab);
      }
    });
  }
  if (next >= 0 && next < count) return move(sections, key, within, next);
  // Out of the section around, next to it.
  const around = find(sections, within);
  if (around?.element.type === "section" && canGo(sections, key, around.within)) {
    return move(sections, key, around.within, around.index + (by === 1 ? 1 : 0));
  }
  if (element.type === "section") return null;
  // What is inside the one that it leaves was already passed.
  const places = placesFor(sections, key).filter(
    (place) => by === -1 || within === null || !find(sections, place)?.around.includes(within),
  );
  const place = places[places.indexOf(within) + by];
  if (place === undefined) return null;
  const end = find(sections, place)?.element;
  const last = end?.type === "section" ? (end.section.content?.length ?? 0) : 0;
  return move(sections, key, place, by === 1 ? 0 : last);
}

/** The widgets, what the modules supply, the links and the lists, in an element or in several. */
export function inside(sections: Section[], key: string): Element[] {
  const elements: Element[] = [];
  each(sections, (one, { element, around }) => {
    const held = one === key || around.includes(key);
    if (held && element.type !== "section" && element.type !== "tab") elements.push(element);
  });
  return elements;
}

/**
 * Another way to arrange a section, with the same content in the same order. In tabs, it all goes in
 * a first one, called `first`. `null` when that would make too many levels.
 */
export function arrange(
  sections: Section[],
  key: string,
  arrangement: SectionArrangement,
  first: Labels,
): Section[] | null {
  const next = edit(sections, key, (element) => {
    if (element.type !== "section") return;
    const { section } = element;
    const before = section.arrangement;
    section.arrangement = arrangement;
    if (arrangement === "tabs" && before !== "tabs") {
      const content = section.content ?? [];
      delete section.content;
      const only = content.flatMap((item) => (item.type === "section" ? [item] : []));
      const inner: Section[] =
        only.length === content.length
          ? only.map(bare)
          : [{ key: freeKey(sections, "section"), width: "full", arrangement: before, content }];
      section.tabs = [{ key: freeKey(sections, "tab"), labels: first, sections: inner }];
    } else if (arrangement !== "tabs" && before === "tabs") {
      section.content = (section.tabs ?? []).flatMap((tab) =>
        tab.sections.map((one) => ({ type: "section" as const, ...one })),
      );
      delete section.tabs;
    }
  });
  return Math.max(0, ...next.map(heightOf)) > MAX_LEVELS ? null : next;
}

/** Of a new tab, whose key will be in the address of the page. */
export function addTab(sections: Section[], key: string, tab: SectionTab): Section[] {
  return edit(sections, key, (element) => {
    if (element.type === "section") (element.section.tabs ??= []).push(tab);
  });
}

/** What a path of the server such as `sections[0].content[2].path` is about, with the rest of it. */
export function elementAt(
  sections: Section[],
  path: string,
): { key: string; field: string } | null {
  let at: unknown = { sections };
  let result: { key: string; field: string } | null = null;
  let left = path;
  for (;;) {
    const step = /^(sections|content|tabs)\[(\d+)\]\.?/.exec(left);
    const list = step && (at as Record<string, unknown[]>)[step[1]!];
    if (!step || !Array.isArray(list)) return result && { ...result, field: left };
    at = list[Number(step[2])];
    if (!at) return result;
    left = left.slice(step[0].length);
    result = { key: (at as { key: string }).key, field: left };
  }
}
