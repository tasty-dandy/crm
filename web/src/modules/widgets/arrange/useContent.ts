import type { ReactNode } from "react";
import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { enumeration } from "../../../i18n/words.ts";
import type { Property, PropertyGridProps, Value } from "../../../property-grid/index.ts";
import { nameProperties, nameValues, renamed, translations } from "../../schemas/objects/Grid.tsx";
import { isOfProgram } from "../blocks.ts";
import {
  definitionGroups,
  definitionProperties,
  definitionValues,
  type Filling,
  formProperty,
} from "../build/settings.tsx";
import { useSent } from "../build/useSent.ts";
import { useWidgetLock } from "../build/useWidgetLock.tsx";
import { reshaped, type Settings, settingsOf } from "../definition.ts";
import { nodesOf } from "../tree/paths.ts";
import { componentOf, objectOf, startOf, useEditor, wayOf } from "./editor.ts";
import { usePlacements, useRecordCount } from "./queries.ts";

export interface Content {
  groups: PropertyGridProps["groups"];
  properties: Property[];
  values: Record<string, Value>;
  /** Whether it was about what the widget is or shows. */
  change: (name: string, value: Value) => boolean;
  warning: ReactNode;
}

/** What a widget is and shows, set where it is placed. The object stays: pages rely on it. */
export function useContent(widget: WidgetDetail, placed: PlacedWidget): Content {
  const { data, shown, languages, back, setWidget, toWidgetGuard } = useEditor();
  const { tenant } = useTenant();
  const lock = useWidgetLock(!isOfProgram(data, widget.object));
  const settings = settingsOf(widget);
  const component = componentOf(data, widget.component);
  const { information } = objectOf(data, widget)!;
  const way = wayOf(data, placed);
  const here = nodesOf(data.objects, way, data.screen.object === null)?.at(-1);
  // It must go on meaning something on the other pages.
  const elsewhere = usePlacements(data, widget) ?? [];
  const several = Boolean(here?.many) || elsewhere.some(({ way: { many } }) => many);
  const sent = useSent(data, settings, component.reading === "button");

  const guard = settings.definition.button?.guard ?? settings.definition.guard;
  const seen = data.screen.object !== null && shown.record === null ? null : shown;
  const asked = guard ? { object: widget.object, ...startOf(data, way) } : null;
  const total = useRecordCount(seen, asked);
  const met = useRecordCount(seen, asked, guard);

  const change = (next: Settings) => setWidget(widget.key, next);
  const filling: Filling = {
    settings,
    component,
    information,
    several,
    languages,
    guards: data.guards,
    events: sent.events,
    readOnly: Boolean(lock),
    met: guard && met !== null && total !== null ? t.arrange.met(met, total) : undefined,
    change,
    back,
    from: named(widget.labels),
    toGuard: (path, place) => toWidgetGuard(path, placed.key, place),
  };
  const others = widget.used_by.filter(({ id }) => id !== data.layout.id);
  return {
    groups: [
      { key: "general", label: t.objects.general },
      ...translations(tenant),
      // A button reads nothing but its record.
      ...(component.reading === "button" ? [] : [{ key: "data", label: t.arrange.data }]),
      ...definitionGroups(filling),
    ],
    properties: [
      ...nameProperties(tenant, filling.readOnly),
      formProperty(data, filling, widget.object),
      ...definitionProperties(filling),
    ],
    values: {
      ...nameValues(widget.labels),
      component: component.key,
      ...definitionValues(filling),
    },
    change: (name, value) => {
      const labels = renamed(widget.labels, name, value);
      if (labels) change({ ...settings, labels });
      else if (name === "component") {
        const form = componentOf(data, String(value));
        const definition = reshaped(settings.definition, form, information, several);
        change({ ...settings, component: form.key, definition });
      } else if (name.startsWith("definition.") || name.startsWith("text ")) {
        change(sent.changed(name, value));
      } else return false;
      return true;
    },
    warning:
      lock ||
      (others.length > 0 &&
        t.arrange.alsoOn(enumeration(others.map(({ labels }) => named(labels))))),
  };
}
