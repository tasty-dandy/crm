/** The everyday screens, among what the search finds. */
import { plain } from "../../ui/matching.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import type { Branch } from "../menu.ts";
import type { MenuItem } from "../module.ts";

export interface Screen {
  /** From the address of the tenant. */
  path: string;
  label: string;
  /** Name of what it is in. */
  inside?: string;
  icon: IconName;
  color: Color;
}

/** Those of the menu, which only has what someone may open. */
export function screensIn(branches: Branch[]): Screen[] {
  const of = ({ path, label, icon, color }: MenuItem) => ({ path, label, icon, color });
  return branches.flatMap(({ item, inside }) => [
    ...(item.title ? [] : [of(item)]),
    ...inside.map((one) => ({ ...of(one), inside: item.label })),
  ]);
}

/** « Réglages › Rôles ». */
export const whereIs = ({ label, inside }: Screen) => (inside ? `${inside} › ${label}` : label);

export interface FoundScreens {
  /** Their name starts with what is typed: they come before the records. */
  first: Screen[];
  /** They come after. */
  last: Screen[];
}

/** The screens that have every word, in their name or in the name of what they are in. */
export function findScreens(screens: Screen[], text: string): FoundScreens {
  const wanted = plain(text).split(/\s+/).join(" ");
  const words = wanted.split(" ").filter(Boolean);
  if (words.length === 0) return { first: [], last: [] };
  const found = screens.filter((screen) => {
    const all = plain(`${screen.inside ?? ""} ${screen.label}`);
    return words.every((word) => all.includes(word));
  });
  const isFirst = ({ label }: Screen) => plain(label).startsWith(wanted);
  return { first: found.filter(isFirst), last: found.filter((one) => !isFirst(one)) };
}
