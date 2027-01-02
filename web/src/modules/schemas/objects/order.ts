import type { Labels } from "../../../api/types/Labels.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";

interface Item {
  id: string;
  labels: Labels;
}

/** Not the id of anything, nor the key of a field. The server says the same. */
export const FIRST = "-first";

/** What comes before it among its siblings. At the end when it is not there yet. */
export function placeAmong(siblings: Item[], id?: string): string {
  const index = siblings.findIndex((item) => item.id === id);
  return siblings[(index === -1 ? siblings.length : index) - 1]?.id ?? FIRST;
}

/** Where it can go: first, or after one of the others. */
export const placeOptions = (siblings: Item[], id?: string) => [
  { value: FIRST, label: t.objects.first },
  ...siblings
    .filter((item) => item.id !== id)
    .map((item, index) => ({
      value: item.id,
      label:
        // What is not there yet goes last.
        id === undefined && index === siblings.length - 1
          ? t.objects.atEnd
          : t.objects.after(named(item.labels)),
    })),
];

/** The ids in their new order. */
export function reordered(siblings: Item[], id: string, after: string): string[] {
  const ids = siblings.map((item) => item.id).filter((other) => other !== id);
  // At the end if the one before it is gone meanwhile.
  const at = after === FIRST ? 0 : ids.indexOf(after) + 1 || ids.length;
  return ids.toSpliced(at, 0, id);
}
