/** On the right of an automation: one of its boxes. */
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import type { AutomationWay } from "../../../api/types/AutomationWay.ts";
import { t } from "../../../i18n/index.ts";
import type { Choice, Property, Value } from "../../../property-grid/index.ts";
import { boxText, type Names } from "./words.ts";
import { END, exitOf, exitsOf, limited, linked, OUTCOMES, type Outcome } from "./graph.ts";

/** Never the key of a box. */
export const NOWHERE = "·";

export interface WaysPart {
  properties: Property[];
  values: Record<string, Value>;
  /** `null` when the property is not one of these. */
  changed: (key: string, value: Value) => AutomationBox[] | null;
}

/** « Et ensuite »: where each of the three outcomes leads. */
export function waysPart(names: Names, box: AutomationBox, at: string, readOnly: boolean): WaysPart {
  const texts = t.automations;
  const { boxes } = names;
  const line = { group: "next", readOnly } as const;
  const choicesOf = (keys: string[], nowhere: string): Choice[] => [
    { value: NOWHERE, label: nowhere },
    ...keys.map((key) => ({ value: key, label: boxText(names, key) })),
  ];
  const all = boxes.map(({ key }) => key);

  function propertiesOf(outcome: Outcome): Property[] {
    const way = box[outcome];
    const own: Property = {
      ...line,
      key: `${at}.${outcome}`,
      label: texts.outcomes[outcome],
      type: "choice",
      required: true,
      choices: choicesOf(all, texts.nowhere[outcome]),
      ...(outcome === "started" && way && { help: texts.startedHelp }),
      ...(outcome === "failed" && {
        status: way ? undefined : { tone: "error" as const, text: texts.nobody },
      }),
    };
    if (!way?.limit) return [own];
    const { max } = way.limit;
    return [
      own,
      {
        ...line,
        key: `${at}.${outcome}.limit.max`,
        label: texts.max,
        type: "number",
        required: true,
        ...(!readOnly && { help: texts.maxHelp }),
      },
      {
        ...line,
        key: `${at}.${outcome}.limit.exit`,
        label: max ? texts.afterTimes(max) : texts.exit,
        type: "choice",
        required: true,
        choices: choicesOf(exitsOf(boxes, box.key, outcome), texts.end),
      },
    ];
  }

  const valuesOf = (outcome: Outcome, way: AutomationWay | null): [string, Value][] => [
    [`${at}.${outcome}`, way?.to ?? NOWHERE],
    [`${at}.${outcome}.limit.max`, way?.limit?.max ?? null],
    [`${at}.${outcome}.limit.exit`, way?.limit?.exit === END ? NOWHERE : exitOf(way)],
  ];

  return {
    properties: OUTCOMES.flatMap(propertiesOf),
    values: Object.fromEntries(OUTCOMES.flatMap((outcome) => valuesOf(outcome, box[outcome]))),
    changed(key, value) {
      const chosen = value === null || value === NOWHERE ? null : String(value);
      for (const outcome of OUTCOMES) {
        const own = `${at}.${outcome}`;
        if (key === own) return linked(boxes, box.key, outcome, chosen);
        if (key === `${own}.limit.max`) {
          // The server only knows whole numbers: it tells what is missing.
          const max = typeof value === "number" && Number.isInteger(value) && value >= 0 ? value : null;
          return limited(boxes, box.key, outcome, { max });
        }
        if (key === `${own}.limit.exit`) {
          const exit = value === NOWHERE ? END : chosen ? { box: chosen } : null;
          return limited(boxes, box.key, outcome, { exit });
        }
      }
      return null;
    },
  };
}
