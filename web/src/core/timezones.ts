/** The time zones, in words: « Paris (UTC+1) ». */
import { culture, t } from "../i18n/index.ts";

/** « Indian/Reunion » is « Reunion », « America/Argentina/Buenos_Aires » is « Buenos Aires ». */
export const cityOf = (zone: string) => zone.split("/").at(-1)!.replaceAll("_", " ");

/** « UTC+1 », as it is at this time. */
export function offsetOf(zone: string, now = new Date()): string {
  const parts = new Intl.DateTimeFormat("en-GB", { timeZone: zone, timeZoneName: "shortOffset" })
    .formatToParts(now);
  const offset = parts.find(({ type }) => type === "timeZoneName")?.value ?? "";
  return offset.replace("GMT", "UTC").replace("-", "−");
}

/** « 2027-01-04 »: the day that it is there. */
export function todayIn(zone: string, now: Date): string {
  const day = (timeZone?: string) => new Intl.DateTimeFormat("sv-SE", { timeZone }).format(now);
  try {
    return day(zone);
  } catch {
    // The browser is older than this one.
    return day();
  }
}

export function zoneText(zone: string, now = new Date()): string {
  try {
    return `${cityOf(zone)} (${offsetOf(zone, now)})`;
  } catch {
    // The browser is older than this one.
    return cityOf(zone);
  }
}

/** Those to choose from, by region. `current` is among them, even if the browser has it not. */
export function zoneOptions(current: string, now = new Date()) {
  const regions = t.dates.zones.regions;
  const all = new Set([...Intl.supportedValuesOf("timeZone"), current]);
  return [...all]
    .map((zone) => {
      const region = zone.split("/")[0]!;
      return { value: zone, label: zoneText(zone, now), group: regions[region] ?? t.dates.others };
    })
    .toSorted(
      (a, b) => a.group.localeCompare(b.group, culture) || a.label.localeCompare(b.label, culture),
    );
}
