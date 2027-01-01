/** What a field asks of its values, in the property grid: a norm, or limits. */
import { ApiError } from "../../../api/error.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { Norm } from "../../../api/types/Norm.ts";
import { t } from "../../../i18n/index.ts";
import type { Property, Value } from "../../../property-grid/index.ts";

export type Rules = Pick<Field, "norm" | "minimum" | "maximum">;
type Limit = "minimum" | "maximum";

export const NO_RULES: Rules = { norm: null, minimum: null, maximum: null };

export const rulesOf = ({ norm, minimum, maximum }: Rules): Rules => ({ norm, minimum, maximum });

export const hasRules = ({ norm, minimum, maximum }: Rules) =>
  norm !== null || minimum !== null || maximum !== null;

/** Not the key of a norm. */
export const NEW_NORM = "+";
/** In a list where something is always chosen. */
const NONE = "";
/** The same for a limit, in the words of the server. */
const NO_LIMIT = "none";

/** The day when a value is typed, in the words of the server. */
const TODAY = "today";
/** A date still to be chosen. */
const NO_DAY = "";
const FIXED = "fixed";
const kindKey = (limit: Limit) => `${limit}.kind`;

interface NormOptions {
  norms: Norm[];
  norm: string | null;
  /** Of the company. */
  name: string;
  /** Opens the norm of a field that cannot be changed. */
  onOpen: (norm: string) => void;
}

/** The norm, as the server tells it, with what can be made on the way. */
export function normProperty(
  asked: Property,
  { norms, norm: key, name, onOpen }: NormOptions,
): Property {
  if (asked.type !== "choice") return asked;
  const norm = norms.find((one) => one.key === key);
  const own = norms.filter(({ module }) => !module).map((one) => one.key);
  return {
    ...asked,
    // « Aucune » is one of the choices.
    required: true,
    choices: [
      { value: NONE, label: t.norms.none },
      ...asked.choices.map((one) =>
        own.includes(one.value) ? { ...one, group: t.norms.ofTenant(name) } : one,
      ),
      { value: NEW_NORM, label: `＋ ${t.norms.add}` },
    ],
    ...(norm && { help: t.norms.exampleIs(norm.example) }),
    ...(norm && !norm.module && { onOpen: () => onOpen(norm.key) }),
  };
}

const kindOf = (limit: Rules[Limit]) =>
  limit === null ? NO_LIMIT : limit === TODAY ? TODAY : FIXED;

export function ruleValues({ norm, minimum, maximum }: Rules): Record<string, Value> {
  const shown = (limit: Rules[Limit]) =>
    typeof limit === "number" || typeof limit === "string" ? limit : null;
  return {
    norm: norm ?? NONE,
    minimum: shown(minimum),
    maximum: shown(maximum),
    [kindKey("minimum")]: kindOf(minimum),
    [kindKey("maximum")]: kindOf(maximum),
  };
}

/** The rules once this property is changed. `null` when it is not one of them. */
export function changedRules(
  type: FieldType,
  rules: Rules,
  key: string,
  value: Value,
): Rules | null {
  if (key === "norm") return { ...rules, norm: value ? String(value) : null };
  for (const limit of ["minimum", "maximum"] as const) {
    if (key === limit) return { ...rules, [limit]: value ?? (type === "date" ? NO_DAY : null) };
    if (key === kindKey(limit)) {
      return { ...rules, [limit]: value === TODAY ? TODAY : value === FIXED ? NO_DAY : null };
    }
  }
  return null;
}

/** Refused here when a date is still to be chosen: the server would only say that it is not one. */
export function rulesToSend(rules: Rules): Rules {
  for (const limit of ["minimum", "maximum"] as const) {
    if (rules[limit] === NO_DAY) throw new ApiError(422, "invalid", limit, { reason: "required" });
  }
  return rulesOf(rules);
}
