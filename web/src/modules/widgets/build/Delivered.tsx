/** What was changed in a widget of a module since the version of its settings, and the way back. */
import { useQuery } from "@tanstack/react-query";
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetInput } from "../../../api/types/WidgetInput.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { capital, languageName, number } from "../../../i18n/words.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { Button, ErrorNote } from "../../../ui/controls.tsx";
import { WIDGETS } from "../../records/queries.ts";
import { type Building, useWidgetChange, useWidgetForm } from "../arrange/queries.ts";
import { definitionProperties, definitionValues, type Filling } from "./settings.tsx";

export function Changed({
  widget,
  data,
  filling,
  idle,
  onDone,
}: {
  widget: WidgetDetail;
  data: Building;
  /** As it is saved. */
  filling: Filling;
  /** Something is being typed: it would be lost. */
  idle: boolean;
  onDone: (saved: WidgetDetail) => void;
}) {
  const { tenant, api } = useTenant();
  const address = `/widgets/${widget.id}/delivered`;
  const { version } = widget;
  const former = useQuery({
    queryKey: [tenant.id, WIDGETS, address, version],
    queryFn: () => api<WidgetInput | null>("GET", address),
  });
  const back = useWidgetChange<void, WidgetDetail>(
    (send) => send("POST", `${address}?${new URLSearchParams({ version })}`),
    { onDone },
  );
  const was = former.data ?? null;
  // Its form may be gone with its module.
  const known =
    was !== null &&
    data.components.some(({ key }) => key === was.component) &&
    data.objects.some(({ object }) => object === was.object);
  const form = useWidgetForm(null, known ? was : null).data;
  if (!was || (known && !form)) return null;
  return (
    <div className="banner plain">
      <div>
        <strong>{t.building.changedHere}</strong> {t.reference.ofModule}
        <ul>
          {differences(was, widget, data, filling, form).map(({ label, text }) => (
            <li key={label}>
              {label}
              {t.common.colon}
              {text}
            </li>
          ))}
        </ul>
        <ErrorNote error={back.error} />
      </div>
      <Button writes idle={idle} busy={back.isPending} onClick={() => back.mutate()}>
        {t.reference.takeBack}
      </Button>
    </div>
  );
}

/** What the module says, where it is not the same. */
function differences(
  former: WidgetInput,
  widget: WidgetDetail,
  { components, objects }: Building,
  filling: Filling,
  /** Of what the module says. */
  form: ActionForm | undefined,
) {
  const [own] = filling.languages;
  const languages = Object.keys({ ...widget.labels, ...former.labels }) as (keyof typeof former.labels)[];
  const names = languages
    .filter((language) => former.labels[language] !== widget.labels[language])
    .map((language) => ({
      label: language === own ? t.common.name : capital(languageName(language)),
      text: former.labels[language] || t.arrange.nothing,
    }));
  const component = components.find(({ key }) => key === former.component);
  const object = objects.find((one) => one.object === former.object);
  const others = [
    ...(former.component === widget.component
      ? []
      : [{ label: t.arrange.form, text: component ? named(component.names) : former.component }]),
    ...(former.object === widget.object
      ? []
      : [{ label: t.objects.object, text: object ? named(object.one) : former.object }]),
  ];
  // What it read of others means nothing here.
  if (!component || !object || others.length > 0) return [...names, ...others];
  const was: Filling = {
    ...filling,
    settings: former,
    component,
    form,
    readOnly: true,
  };
  const now = definitionValues(filling);
  const then = definitionValues(was);
  const properties = definitionProperties(was).filter(
    ({ key }) => (then[key] ?? null) !== (now[key] ?? null),
  );
  return [
    ...names,
    ...properties.map((property) => ({
      label: property.label,
      text: textOf(property, then[property.key]),
    })),
  ];
}

function textOf(property: Property, value: Value | undefined): string {
  if (property.type === "check") return value ? t.common.yes : t.common.no;
  if (value === undefined || value === null || value === "") {
    return (property.type === "choice" && property.none) || t.arrange.nothing;
  }
  if (property.type === "choice") {
    return property.choices.find((one) => one.value === value)?.label ?? String(value);
  }
  return typeof value === "number" ? number(value) : String(value);
}
