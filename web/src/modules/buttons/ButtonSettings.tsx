/** What the grid of a « Button » has no room for. */
import { useQuery } from "@tanstack/react-query";
import type { BusinessEvent } from "../../api/types/BusinessEvent.ts";
import type { Field } from "../../api/types/Field.ts";
import type { FieldSource } from "../../api/types/FieldSource.ts";
import type { WidgetButton } from "../../api/types/WidgetButton.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import { useTenant } from "../../core/tenant.ts";
import { ButtonRules } from "./ButtonRules.tsx";
import { Effect } from "./Effect.tsx";
import { EventValues } from "./EventValues.tsx";
import { isAsking } from "./given.ts";
import { insertablesOn } from "./sources.ts";

/** What the fields of an event can be copied from. */
function useSources(object: string, event: string) {
  const { tenant, api } = useTenant();
  const query = new URLSearchParams({ object, event }).toString();
  return useQuery({
    // With the objects: read again when a field changes.
    queryKey: [tenant.id, "schemas", "button sources", query],
    queryFn: () => api<FieldSource[]>("GET", `/widgets/sources?${query}`),
    enabled: event !== "",
  });
}

export function ButtonSettings({
  button,
  object,
  objects,
  event,
  fields,
  readOnly,
  problem,
  onChange,
}: {
  button: WidgetButton;
  /** Type of its records. */
  object: string;
  objects: WidgetObject[];
  /** The one that it sends, once it is known. */
  event: BusinessEvent | undefined;
  /** Of this event. */
  fields: Field[];
  readOnly: boolean;
  problem: (path: string) => string | null;
  onChange: (more: Partial<WidgetButton>) => void;
}) {
  const sources = useSources(object, button.event).data ?? [];
  const insertables = insertablesOn(objects, object);
  const { values = {}, confirm = false, question = [] } = button;
  return (
    <>
      {event && <Effect event={event} />}
      {event && (
        <EventValues
          // What is typed belongs to these fields.
          key={button.event}
          fields={fields}
          values={values}
          sources={sources}
          insertables={insertables}
          readOnly={readOnly}
          problem={(path) => problem(`values.${path}`)}
          onChange={(values) => onChange({ values })}
        />
      )}
      <ButtonRules
        rules={{ confirm, question }}
        insertables={insertables}
        asks={isAsking(values, fields)}
        readOnly={readOnly}
        problem={problem}
        onChange={({ confirm, question }) =>
          onChange({ ...(confirm !== undefined && { confirm }), ...(question && { question }) })
        }
      />
    </>
  );
}
