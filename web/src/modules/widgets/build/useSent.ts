import type { BusinessEvent } from "../../../api/types/BusinessEvent.ts";
import { named } from "../../../i18n/names.ts";
import type { Value } from "../../../property-grid/index.ts";
import { targetOf } from "../../buttons/effect.ts";
import { askedAtFirst } from "../../buttons/given.ts";
import { useApplicationEvents } from "../../events/queries.ts";
import { reachOf } from "../../schemas/objects/needs.ts";
import { useSchemas } from "../../schemas/queries.ts";
import { activeFields } from "../../schemas/values.ts";
import type { Building } from "../arrange/queries.ts";
import { blockOf } from "../blocks.ts";
import type { Settings } from "../definition.ts";
import { redefined, withButton } from "./settings.tsx";

/** What a button can send, for a widget that is being set. */
export function useSent(
  data: Pick<Building, "modules" | "structure">,
  settings: Settings,
  isButton: boolean,
) {
  const { own: sendable = [] } = useApplicationEvents(isButton).data ?? {};
  const schemas = useSchemas().data;
  const { button } = settings.definition;
  const block = blockOf(data.structure, settings.object) ?? "";
  const reach = reachOf(data.modules, block);
  // Those of the base object: every module knows it.
  const isOwn = data.modules.some(({ key }) => key === block);
  const events = data.modules
    .filter(({ key }) => !isOwn || reach.includes(key))
    .map(({ key, labels }) => ({
      module: named(labels),
      events: sendable.filter(({ module }) => module === key),
    }));
  const event: BusinessEvent | undefined = sendable.find((one) => targetOf(one) === button?.event);
  const fieldsOf = (of: string | undefined) => {
    const sent = sendable.find((one) => targetOf(one) === of);
    return activeFields(schemas?.find(({ id }) => id === sent?.schema_id));
  };
  /** The settings once a property is changed. Another event asks for what it needs. */
  const changed = (name: string, value: Value): Settings => {
    const next = redefined(settings, name, value);
    const sends = next.definition.button;
    return sends && sends.event !== button?.event
      ? withButton(next, { ...sends, values: askedAtFirst(fieldsOf(sends.event)) })
      : next;
  };
  return { events, event, fieldsOf, changed };
}
