/** What is told of the values of a field, and to whom, in the property grid. */
import type { Field } from "../../../api/types/Field.ts";
import type { Value } from "../../../property-grid/index.ts";

export type Mask = Pick<Field, "masked" | "visible_characters" | "seen_by">;

/** As the server starts. */
export const NO_MASK: Mask = { masked: false, visible_characters: 4, seen_by: [] };

/** Of a role, before its id, in the words of the server. */
const ROLE = "seen_by.";

export const maskOf = ({ masked, visible_characters, seen_by }: Mask): Mask => ({
  masked,
  visible_characters,
  seen_by,
});

export const maskValues = (mask: Mask): Record<string, Value> => ({
  masked: mask.masked,
  visible_characters: mask.visible_characters,
  ...Object.fromEntries(mask.seen_by.map((role) => [ROLE + role, true])),
});

/** The mask once this property is changed. `null` when it is not about it. */
export function changedMask(mask: Mask, key: string, value: Value): Mask | null {
  if (key === "masked") return { ...mask, masked: value === true };
  // Left empty, it is refused when it is saved.
  if (key === "visible_characters") {
    return { ...mask, visible_characters: typeof value === "number" ? value : -1 };
  }
  if (!key.startsWith(ROLE)) return null;
  const role = key.slice(ROLE.length);
  const others = mask.seen_by.filter((one) => one !== role);
  return { ...mask, seen_by: value === true ? [...others, role] : others };
}

export const sameMask = (one: Mask, other: Mask) =>
  one.masked === other.masked &&
  one.visible_characters === other.visible_characters &&
  one.seen_by.length === other.seen_by.length &&
  one.seen_by.every((role) => other.seen_by.includes(role));
