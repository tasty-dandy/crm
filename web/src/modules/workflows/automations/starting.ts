/** The automations that a service can start. */
import type { Automation } from "../../../api/types/Automation.ts";
import type { Labels } from "../../../api/types/Labels.ts";

/** An automation, as the service that starts it names it. */
export interface Startable {
  /** `m_support.automation:welcome`. */
  target: string;
  labels: Labels;
  /** Type of the records that it is about. */
  object: string;
  /** Key of its module, and its name. */
  module: string;
  group: Labels;
}

type Modules = { key: string; labels: Labels }[];

export const startablesOf = (
  automations: Pick<Automation, "module" | "key" | "labels" | "object">[],
  modules: Modules,
): Startable[] =>
  automations.flatMap(({ module, key, labels, object }) => {
    const group = modules.find((one) => one.key === module)?.labels;
    return group ? [{ target: `m_${module}.automation:${key}`, labels, object, module, group }] : [];
  });
