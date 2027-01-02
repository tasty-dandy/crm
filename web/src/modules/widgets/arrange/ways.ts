/** Whether a widget can go on a screen, and what keeps it away. */
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import { blockOf } from "../blocks.ts";
import { waysFor } from "../definition.ts";
import { type Node, reached } from "../tree/paths.ts";
import { componentOf, formInReach, goesOn, homeOf, inReach, objectsOn, rootsOf } from "./editor.ts";
import type { Arrangement } from "./queries.ts";

type Known = Pick<Arrangement, "screen" | "objects" | "components" | "modules" | "structure">;
type Placed = Pick<WidgetDetail, "object" | "component" | "definition">;

const nodesOn = (data: Known) => reached(objectsOn(data), rootsOf(data));

/** The ways from the record of the screen to those of a widget, the best first. */
export function waysTo(data: Known, widget: Placed, nodes = nodesOn(data)): Node[] {
  const component = componentOf(data, widget.component);
  return inReach(data, widget.object) && formInReach(data, component, widget.object)
    ? waysFor(widget, component, nodes)
    : [];
}

export type Refusal =
  /** The person may not see its records. */
  | { why: "hidden" }
  /** The module of the screen does not say that it needs this one. */
  | { why: "object" | "form"; module: string }
  /** It shows a single record, and only several are there. */
  | { why: "single" }
  /** The page of the reports only takes tables. */
  | { why: "report" }
  /** Nothing leads to its records. */
  | { why: "apart" };

/** Why a widget cannot go on a screen. `null` when it can. */
export function refusalOf(data: Known, widget: Placed, nodes = nodesOn(data)): Refusal | null {
  if (waysTo(data, widget, nodes).length > 0) return null;
  if (!data.objects.some(({ object }) => object === widget.object)) return { why: "hidden" };
  if (!inReach(data, widget.object)) {
    return { why: "object", module: blockOf(data.structure, widget.object) ?? "" };
  }
  const component = componentOf(data, widget.component);
  if (!goesOn(data.screen, component.key)) return { why: "report" };
  if (component.form && homeOf(data) !== null && !formInReach(data, component, widget.object)) {
    return { why: "form", module: component.form.module };
  }
  return { why: nodes.some(({ object }) => object === widget.object) ? "single" : "apart" };
}

/** What cannot go on a screen, each with what keeps it away. */
export function refusedOn(data: Known & Pick<Arrangement, "widgets">) {
  const nodes = nodesOn(data);
  return data.widgets.flatMap((widget) => {
    const refusal = refusalOf(data, widget, nodes);
    return refusal ? [{ widget, refusal }] : [];
  });
}
