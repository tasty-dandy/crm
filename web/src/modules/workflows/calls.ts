/** What the screens say of the outside services that a workflow calls. */
import type { WorkflowCall } from "../../api/types/WorkflowCall.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";

/** Why a call failed. */
export function whyOf(told: JsonValue | null): string {
  const reason = told as unknown as Reason | null;
  // A widget says it otherwise.
  if (reason?.reason === "code_stopped") return t.services.stopped;
  return (reason && textOf(reason)) ?? t.workflows.calls.unknown;
}

/** « Installation · en entrant dans « En cours » ». */
export const placeOf = ({ labels, step, moment }: Pick<WorkflowCall, "labels" | "step" | "moment">) =>
  t.workflows.passedStep(named(labels), t.workflows.momentOf[moment](named(step)));
