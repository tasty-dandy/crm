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

/** Those to choose from. An archived one stays on the record that has it. */
export function valueOptions(all: Value[], current?: string | null) {
  const offered = activeBranch(all);
  const kept = all.filter(({ id }) => id === current && !offered.some((other) => other.id === id));
  return [...offered, ...kept].map(({ id }) => ({ value: id, label: pathName(all, id) }));
}

/** The same for a record, that has the key of the value. */
export function keyOptions(all: Value[], current?: string | null) {
  const keyOf = (id: string) => all.find((value) => value.id === id)?.key ?? id;
  const options = valueOptions(all, all.find(({ key }) => key === current)?.id);
  return options.map(({ value, label }) => ({ value: keyOf(value), label }));
}

/** Where a value can go: neither in itself nor in what is below it. */
export function parentOptions<V extends Value>(all: V[], moved?: V) {
  const inside = new Set(moved && [moved.id, ...below(all, moved.id)]);
  return valueOptions(all, moved?.parent_id).filter(({ value }) => !inside.has(value));
}

const below = (all: Value[], id: string): string[] =>
  childrenOf(all, id).flatMap((child) => [child.id, ...below(all, child.id)]);
