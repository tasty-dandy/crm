import type { IconName } from "../../ui/Icon.tsx";

const ICONS: Record<string, IconName> = {
  number: "figure",
  details: "details",
  list: "rows",
  table: "table",
  bars: "bars",
  timeline: "timeline",
  rail: "steps",
  step_times: "timeline",
  button: "button",
};

/** The icon that tells what a widget looks like. The others are made with code, by the company. */
export const iconOf = (component: string): IconName =>
  Object.hasOwn(ICONS, component) ? ICONS[component]! : "code";
