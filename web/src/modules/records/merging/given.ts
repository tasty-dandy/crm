/** What was chosen to merge two records, whichever of them stays. */
import type { MergeField } from "../../../api/types/MergeField.ts";
import type { MergeItem } from "../../../api/types/MergeItem.ts";
import type { MergeMoved } from "../../../api/types/MergeMoved.ts";
import type { MergePreview } from "../../../api/types/MergePreview.ts";
import type { MergeSide } from "../../../api/types/MergeSide.ts";
import { t } from "../../../i18n/index.ts";
import { number } from "../../../i18n/words.ts";
import { calendarDate } from "../../../ui/format.ts";

export interface Choices {
  /** Ids of the two records. */
  one: string;
  other: string;
  /** The one that stays. */
  kept: string;
  /** From which record each value comes, by its name on the server: the id of that record. */
  from: Record<string, string>;
  /** Which values stay, for the fields that can have several. */
  stay: Record<string, string[]>;
}

export const choicesOf = (one: string, other: string): Choices => ({
  one,
  other,
  kept: one,
  from: {},
  stay: {},
});

/** The values are numbered from the record that stays: those chosen before mean nothing now. */
export const keeping = (choices: Choices, kept: string): Choices =>
  kept === choices.kept ? choices : { ...choices, kept, stay: {} };

export const taking = (choices: Choices, key: string, record: string): Choices => ({
  ...choices,
  from: { ...choices.from, [key]: record },
});

/** As the server asks for it: « kept » or « other ». */
export function given({ other, kept, from, stay }: Choices): Record<string, string | string[]> {
  const sides = Object.entries(from).map(([key, record]) => [
    key,
    record === kept ? "kept" : "other",
  ]);
  return { with: other, kept, ...Object.fromEntries(sides), ...stay };
}

export const fieldKey = (key: string) => `fields.${key}`;
export const answerKey = (key: string) => `answers.${key}`;

export const recordAt = ({ kept, other }: Pick<MergePreview, "kept" | "other">, side: MergeSide) =>
  side === "kept" ? kept.id : other.id;

/** What a record has in a field, as this preview tells it. */
export const itemsOf = (preview: MergePreview, field: MergeField, record: string) =>
  preview.kept.id === record ? field.kept : field.other;

/** The values of a field that stay, once one more does or no longer does. */
export function staying({ key, values }: MergeField, choices: Choices, value: string): Choices {
  const next = (values ?? [])
    .filter((one) => (one.key === value ? !one.stays : one.stays))
    .map((one) => one.key);
  return { ...choices, stay: { ...choices.stay, [fieldKey(key)]: next } };
}

export function itemText(item: MergeItem): string {
  switch (item.type) {
    case "text":
      return item.value;
    case "number":
      return number(item.value);
    case "boolean":
      return item.value ? t.common.yes : t.common.no;
    case "date":
      return calendarDate(item.value);
    case "hidden":
      return t.links.hidden;
  }
}

export const itemsText = (items: MergeItem[]) =>
  items.map(itemText).join(", ") || t.records.empty;

/** What happens to those of a type, in a few words. */
export function movedText({ moved, same, total, stopped }: MergeMoved): string {
  const texts = t.merging;
  const parts = [
    ...(total === null ? [] : [texts.total(total)]),
    ...(same > 0 ? [texts.sameOnBoth(same)] : []),
    ...(stopped > 0 ? [texts.stops(stopped)] : []),
  ];
  if (moved > 0 && total === null) parts.unshift(texts.follows);
  return parts.join(" ");
}
