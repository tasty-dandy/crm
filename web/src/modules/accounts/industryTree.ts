import type { Industry } from "../../api/types/Industry.ts";
import { named } from "../../i18n/names.ts";

export const childrenOf = (all: Industry[], parent: string | null) =>
  all.filter((industry) => industry.parent_id === parent);

/** From the top of the tree down to this industry. */
export function pathOf(all: Industry[], id: string): Industry[] {
  const industry = all.find((industry) => industry.id === id);
  if (!industry) return [];
  return [...(industry.parent_id ? pathOf(all, industry.parent_id) : []), industry];
}

/** « Commerce › Restauration ». */
export const pathName = (all: Industry[], id: string) =>
  pathOf(all, id)
    .map(({ labels }) => named(labels))
    .join(" › ");

/** The industries of a branch that are not archived, each before those below it. */
export function activeBranch(all: Industry[], parent: string | null = null): Industry[] {
  return childrenOf(all, parent)
    .filter((industry) => !industry.archived_at)
    .flatMap((industry) => [industry, ...activeBranch(all, industry.id)]);
}

/** Those to choose from. An archived one stays on the account that has it. */
export function industryOptions(all: Industry[], current?: string | null) {
  const offered = activeBranch(all);
  const kept = all.filter(({ id }) => id === current && !offered.some((other) => other.id === id));
  return [...offered, ...kept].map(({ id }) => ({ value: id, label: pathName(all, id) }));
}

/** Where an industry can go: neither in itself nor in what is below it. */
export function parentOptions(all: Industry[], moved?: Industry) {
  const inside = new Set(moved && [moved.id, ...below(all, moved.id)]);
  return industryOptions(all, moved?.parent_id).filter(({ value }) => !inside.has(value));
}

const below = (all: Industry[], id: string): string[] =>
  childrenOf(all, id).flatMap((child) => [child.id, ...below(all, child.id)]);
