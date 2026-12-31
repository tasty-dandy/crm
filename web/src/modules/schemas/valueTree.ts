import type { Labels } from "../../api/types/Labels.ts";
import { named } from "../../i18n/names.ts";

/** A value of a list, which can be a part of another. */
interface Value {
  id: string;
  key: string;
  parent_id: string | null;
  labels: Labels;
  archived_at: string | null;
}

export const childrenOf = <V extends Value>(all: V[], parent: string | null) =>
  all.filter((value) => value.parent_id === parent);

export const activeChildrenOf = <V extends Value>(all: V[], parent: string | null) =>
  childrenOf(all, parent).filter((value) => !value.archived_at);

/** From the top of the tree down to this value. */
export function pathOf<V extends Value>(all: V[], id: string): V[] {
  const value = all.find((value) => value.id === id);
  if (!value) return [];
  return [...(value.parent_id ? pathOf(all, value.parent_id) : []), value];
}

/** « Commerce › Restauration ». */
export const pathName = (all: Value[], id: string) =>
  pathOf(all, id)
    .map(({ labels }) => named(labels))
    .join(" › ");

/** The values of a branch that are not archived, each before those below it. */
export function activeBranch<V extends Value>(all: V[], parent: string | null = null): V[] {
  return activeChildrenOf(all, parent).flatMap((value) => [value, ...activeBranch(all, value.id)]);
}

/** Those not offered any more, each before those below it. */
export const withdrawnBranch = <V extends Value>(all: V[], parent: string | null = null): V[] =>
  childrenOf(all, parent).flatMap((value) =>
    value.archived_at
      ? [value, ...allBelow(all, value.id)]
      : withdrawnBranch(all, value.id),
  );

const allBelow = <V extends Value>(all: V[], parent: string): V[] =>
  childrenOf(all, parent).flatMap((value) => [value, ...allBelow(all, value.id)]);

/** Whether a value is not offered any more: it was withdrawn, or one that contains it was. */
export const isWithdrawn = (all: Value[], id: string) =>
  pathOf(all, id).some((value) => value.archived_at);

/** The same for what a record has. One that is not in the list any more is not offered either. */
export function isKeyWithdrawn(all: Value[], key: string) {
  const value = all.find((value) => value.key === key);
  return !value || isWithdrawn(all, value.id);
}

export interface ValueOption {
  value: string;
  label: string;
  /** Only shown because it is the present one: it cannot be chosen. */
  withdrawn?: true;
}

/** Those to choose from. A withdrawn one stays on the record that has it. */
export function valueOptions(all: Value[], current?: string | null): ValueOption[] {
  const option = ({ id }: Value) => ({ value: id, label: pathName(all, id) });
  const kept = all.filter(({ id }) => id === current && isWithdrawn(all, id));
  return [
    ...activeBranch(all).map(option),
    ...kept.map((value) => ({ ...option(value), withdrawn: true as const })),
  ];
}

/** The same for a record, that has the key of the value. */
export function keyOptions(all: Value[], current?: string | null): ValueOption[] {
  const keyOf = (id: string) => all.find((value) => value.id === id)?.key ?? id;
  const options = valueOptions(all, all.find(({ key }) => key === current)?.id);
  return options.map((option) => ({ ...option, value: keyOf(option.value) }));
}

/** Where a value can go: neither in itself nor in what is below it. */
export function parentOptions<V extends Value>(all: V[], moved?: V) {
  const inside = new Set(moved && [moved, ...allBelow(all, moved.id)].map(({ id }) => id));
  return valueOptions(all, moved?.parent_id).filter(({ value }) => !inside.has(value));
}
