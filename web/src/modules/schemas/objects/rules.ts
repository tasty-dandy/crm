/** What a field asks of its values, in the property grid: a norm, or limits. */
import { ApiError } from "../../../api/error.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { Norm } from "../../../api/types/Norm.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Choice, Property, Value } from "../../../property-grid/index.ts";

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

/** The day when a value is typed, in the words of the server. */
const TODAY = "today";
/** A date still to be chosen. */
const NO_DAY = "";
const FIXED = "fixed";
const kindKey = (limit: Limit) => `${limit}.kind`;

interface Shown {
  type: FieldType;
  rules: Rules;
  readOnly: boolean;
  norms: Norm[];
  /** Of the company. */
  name: string;
  /** Opens the norm of a field that cannot be changed. */
  onOpen: (norm: string) => void;
}

export function ruleProperties({ type, rules, readOnly, norms, name, onOpen }: Shown): Property[] {
  const common = { group: "entry", readOnly } as const;
  if (type === "text") {
    const norm = norms.find(({ key }) => key === rules.norm);
    return [
      {
        ...common,
        key: "norm",
        label: t.norms.norm,
        type: "choice",
        // « Aucune » is one of the choices.
        required: true,
        choices: normChoices(norms, name),
        ...(norm && { help: t.norms.exampleIs(norm.example) }),
        ...(norm && !norm.module && { onOpen: () => onOpen(norm.key) }),
      },
    ];
  }
  if (type === "number") {
    return [
      { ...common, key: "minimum", label: t.norms.minimum, type: "number" },
      {
        ...common,
        key: "maximum",
        label: t.norms.maximum,
        type: "number",
        ...(!readOnly && { help: t.norms.emptyLimit }),
      },
    ];
  }
  if (type !== "date") return [];
  const limit = (key: Limit, label: string, day: string): Property[] => [
    {
      ...common,
      key: kindKey(key),
      label,
      type: "choice",
      required: true,
      choices: [
        { value: NONE, label: t.norms.noLimit },
        { value: TODAY, label: t.norms.entryDay },
        { value: FIXED, label: t.norms.fixedDate },
      ],
    },
    ...(kindOf(rules[key]) === FIXED
      ? [{ ...common, key, label: day, type: "date", required: true } as const]
      : []),
  ];
  return [
    ...limit("minimum", t.norms.notBefore, t.norms.firstDay),
    ...limit("maximum", t.norms.notAfter, t.norms.lastDay),
  ];
}

function normChoices(norms: Norm[], name: string): Choice[] {
  const choices = (all: Norm[], group: string) =>
    all
      .map(({ key, labels }) => ({ value: key, label: named(labels), group }))
      .toSorted((a, b) => a.label.localeCompare(b.label, culture));
  return [
    { value: NONE, label: t.norms.none },
    ...choices(
      norms.filter(({ module }) => module),
      t.norms.ofCrm,
    ),
    ...choices(
      norms.filter(({ module }) => !module),
      t.norms.ofTenant(name),
    ),
    { value: NEW_NORM, label: `＋ ${t.norms.add}` },
  ];
}

const kindOf = (limit: Rules[Limit]) =>
  limit === null ? NONE : limit === TODAY ? TODAY : FIXED;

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
