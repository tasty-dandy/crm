import type { MenuItem } from "./module.ts";

/** Each entry that names another one comes just after it. */
export function inOrder(items: MenuItem[]): MenuItem[] {
  const known = new Set(items.map(({ name }) => name));
  const ordered = new Set<MenuItem>();
  const add = (item: MenuItem) => {
    if (ordered.has(item)) return;
    ordered.add(item);
    if (item.name) items.filter(({ follows }) => follows === item.name).forEach(add);
  };
  items.filter(({ follows }) => !follows || !known.has(follows)).forEach(add);
  // Those that only follow each other.
  items.forEach(add);
  return [...ordered];
}

/** An entry of the first level, with those under it. */
export interface Branch {
  item: MenuItem;
  inside: MenuItem[];
}

/**
 * The entries that someone sees, already in order. One whose entry above is not there takes its
 * place on the first level: it can always be reached. A title with nothing under it is left out.
 */
export function branches(items: MenuItem[]): Branch[] {
  const first = new Set(items.flatMap(({ name, under }) => (name && !under ? name : [])));
  const isInside = ({ under, title }: MenuItem) => !title && under !== undefined && first.has(under);
  return items
    .filter((item) => !isInside(item))
    .map((item) => ({
      item,
      inside: item.under ? [] : items.filter((one) => isInside(one) && one.under === item.name),
    }))
    .filter(({ item, inside }) => !item.title || inside.length > 0);
}
