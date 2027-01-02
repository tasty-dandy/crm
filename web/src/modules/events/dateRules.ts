/** The dates of the records that have an event leave: what is set, and what is said of it. */
import type { DateObject } from "../../api/types/DateObject.ts";
import type { DateRule } from "../../api/types/DateRule.ts";
import type { DateRuleInput } from "../../api/types/DateRuleInput.ts";
import type { DateRulePlace } from "../../api/types/DateRulePlace.ts";
import type { Departure } from "../../api/types/Departure.ts";
import type { PresetFill } from "../../api/types/PresetFill.ts";
import { cityOf } from "../../core/timezones.ts";
import { culture, perCulture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import type { Choice } from "../../property-grid/index.ts";
import { textOf } from "../../i18n/messages.ts";
import type { Reason } from "../../i18n/words.ts";

type Delay = Pick<DateRule, "amount" | "unit" | "side">;

/** « 30 jours avant Date de fin ». */
export const ruleText = ({ amount, unit, side, labels }: Delay & Pick<DateRule, "labels">) =>
  t.dates.rule(amount, unit, side, named(labels));

/** What a new one starts with: the first records of the module that have a date. */
export function newRule(objects: DateObject[]): DateRuleInput {
  const first = objects.find(({ dates }) => dates.length > 0);
  return {
    object: first?.object ?? "",
    field: first?.dates[0]?.key ?? "",
    amount: 30,
    unit: "day",
    side: "before",
    at: "08:00",
    timezone: null,
    guard: null,
    when_past: "nothing",
    values: {},
  };
}

export const inputOf = (rule: DateRule): DateRuleInput => ({
  object: rule.object,
  field: rule.field,
  amount: rule.amount,
  unit: rule.unit,
  side: rule.side,
  at: rule.at,
  timezone: rule.timezone,
  guard: rule.guard,
  when_past: rule.when_past,
  values: rule.values,
});

/** On other records, nothing of the present ones is left: only what never changes. */
export function movedTo(draft: DateRuleInput, object: DateObject): DateRuleInput {
  const constants = Object.entries(draft.values).filter(([, fill]) => fill.mode === "constant");
  return {
    ...draft,
    object: object.object,
    field: object.dates[0]?.key ?? "",
    timezone: null,
    guard: null,
    values: Object.fromEntries(constants),
  };
}

/** As the value of a drop-down list. Nothing for the time zone of the company. */
export const placeKey = (place: DateRulePlace | null) =>
  place ? `${place.object}:${place.link ?? ""}` : "";

export function placeChoices(object: DateObject | undefined, timezone: string): Choice[] {
  return [
    { value: "", label: t.dates.ofCompany(cityOf(timezone)) },
    ...(object?.places ?? []).map((place) => ({
      value: placeKey(place),
      label: place.link_labels
        ? t.dates.ofLink(named(place.one), named(place.link_labels))
        : t.dates.ofRecord(named(place.one)),
    })),
  ];
}

export function placeFrom(object: DateObject | undefined, key: string): DateRulePlace | null {
  const place = object?.places.find((one) => placeKey(one) === key);
  return place ? { object: place.object, link: place.link } : null;
}

const CONSTANT = "constant";

/** Where a field of the event takes its value: nothing, always the same one, or the record. */
export function fillChoices(object: DateObject | undefined, field: string): Choice[] {
  const suited = (object?.sources ?? []).filter(({ suits }) => suits.includes(field));
  return [
    { value: "", label: t.dates.empty },
    { value: CONSTANT, label: t.dates.constant },
    ...suited.map(({ key, from, labels }) => ({
      value: key,
      // As it is closed: the group is not seen.
      label: `${capital(named(from))} › ${named(labels)}`,
    })),
  ];
}

export const fillKey = (fill: PresetFill | undefined) =>
  fill?.mode === "copy" ? fill.source : fill ? CONSTANT : "";

export function fillFrom(key: string): PresetFill | null {
  if (!key) return null;
  return key === CONSTANT ? { mode: "constant", value: null } : { mode: "copy", source: key };
}

/** What was chosen stays in sight, even if it does not exist any more. */
export const withCurrent = (choices: Choice[], current: string): Choice[] =>
  !current || choices.some(({ value }) => value === current)
    ? choices
    : [...choices, { value: current, label: t.dates.gone, withdrawn: true }];

const days = perCulture(
  (of) => new Intl.DateTimeFormat(of, { day: "2-digit", month: "2-digit", year: "numeric" }),
);
const times = perCulture(
  (of) => new Intl.DateTimeFormat(of, { hour: "2-digit", minute: "2-digit" }),
);

/** « 01/03/2027 », for a calendar date or a moment without a time zone. */
export const shortDay = (day: string) => days().format(new Date(`${day.slice(0, 10)}T00:00`));

/** « 01/03/2027 à 08:00 », as the clocks show it there. */
export const leavesAt = ({ leaves }: Pick<Departure, "leaves">) =>
  t.dates.leavesAt(shortDay(leaves), times().format(new Date(leaves)));

/** The day the date changed, compared with today. */
function moved(at: string, now: Date): string {
  const day = new Date(at);
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (day.toDateString() === now.toDateString()) return t.dates.movedToday;
  if (day.toDateString() === yesterday.toDateString()) return t.dates.movedYesterday;
  return t.dates.movedOn(days().format(day));
}

/** Why it leaves then, or why it does not. */
export function whyText(
  departure: Departure,
  rule: Delay,
  guard: string,
  now = new Date(),
): string {
  const { state, typed, moved_at, reason } = departure;
  switch (state) {
    case "past":
      return typed
        ? t.dates.pastTyped(leavesAt(departure))
        : t.dates.pastBefore(leavesAt(departure));
    case "unmet":
      return t.dates.unmet(guard);
    case "refused":
      return [t.dates.refused, reason && textOf(reason as unknown as Reason)]
        .filter(Boolean)
        .join(" ");
    default: {
      const delay = t.dates.delay(rule.amount, rule.unit, rule.side);
      return moved_at ? `${delay}, ${moved(moved_at, now)}` : delay;
    }
  }
}

export const byName = (a: Choice, b: Choice) => a.label.localeCompare(b.label, culture);
