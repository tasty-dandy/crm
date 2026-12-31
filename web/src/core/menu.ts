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
