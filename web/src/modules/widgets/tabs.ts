/**
 * The open tabs of a screen are in its address, by key: a link opens the same ones,
 * and so does going back.
 */
import type { SectionView } from "../../api/types/SectionView.ts";
import type { TabView } from "../../api/types/TabView.ts";

export const TAB = "onglet";

/** A tab, and those around it: they are open too when it is. */
interface Place {
  /** The tabs next to it, itself included. */
  among: string[];
  key: string;
}

function wayTo(key: string, sections: SectionView[]): Place[] | null {
  for (const { tabs, content } of sections) {
    const among = tabs.map((tab) => tab.key);
    if (among.includes(key)) return [{ among, key }];
    const inside = wayTo(key, content.flatMap((item) => (item.type === "section" ? [item] : [])));
    if (inside) return inside;
    for (const tab of tabs) {
      const further = wayTo(key, tab.sections);
      if (further) return [{ among, key: tab.key }, ...further];
    }
  }
  return null;
}

/** The one that shows among some: asked for, or around one that is, or else the first. */
export function openTab(tabs: TabView[], asked: string[]): TabView | undefined {
  return (
    tabs.find(({ key }) => asked.includes(key)) ??
    tabs.find(({ sections }) => asked.some((key) => wayTo(key, sections))) ??
    tabs[0]
  );
}

/** What to ask for to open one more, in place of those next to it. */
export function withTab(sections: SectionView[], asked: string[], key: string): string[] {
  const way = wayTo(key, sections) ?? [];
  const left = asked.filter(
    (one) => wayTo(one, sections) && !way.some(({ among }) => among.includes(one)),
  );
  return [...way.map((place) => place.key), ...left];
}
