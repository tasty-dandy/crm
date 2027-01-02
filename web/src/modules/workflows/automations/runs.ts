/** What the page of a record says of the automations that started on it. */
import type { AutomationPassage } from "../../../api/types/AutomationPassage.ts";
import type { AutomationRun } from "../../../api/types/AutomationRun.ts";
import type { WorkflowTrigger } from "../../../api/types/WorkflowTrigger.ts";
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import { t } from "../../../i18n/index.ts";
import { textOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Reason } from "../../../i18n/words.ts";
import { moment } from "../../../ui/format.ts";
import { chosenTexts, filledTexts } from "../../records/changes.ts";
import { whyOf } from "../calls.ts";

/** What had one start: « Compte · Création », or what launched it. */
export function byText(by: WorkflowTrigger): string {
  const texts = t.automations.runs;
  if (by.kind === "launch") return senderText(by);
  return by.kind === "event" ? t.workflows.eventOf(named(by.object), named(by.labels)) : texts.start;
}

/** A workflow in one of its steps, or an automation. */
function senderText({ workflow, to }: Extract<WorkflowTrigger, { kind: "launch" }>): string {
  const texts = t.automations.runs;
  return to ? texts.byWorkflow(named(workflow), named(to)) : texts.byAutomation(named(workflow));
}

/** « Envoyer un SMS, 2e fois ». */
export const passageName = ({ service, turn }: Pick<AutomationPassage, "service" | "turn">) =>
  turn > 1 ? t.automations.runs.again(named(service), turn) : named(service);

/** `waiting`: until a date. `running`: it is being done. */
export type State = "succeeded" | "failed" | "stopped" | "waiting" | "running";

export const stateOf = ({ outcome, due_at }: Pick<AutomationPassage, "outcome" | "due_at">): State =>
  outcome ?? (due_at ? "waiting" : "running");

/** Why a box failed: « Champ « Dossier » : Obligatoire. ». */
function failureText({ field, reason }: Pick<AutomationPassage, "field" | "reason">): string {
  const why = whyOf(reason);
  return field ? t.automations.runs.field(named(field), why) : why;
}

/** What a passage says beside its result. The record that it made is told apart. */
export function passageDetails(
  passage: AutomationPassage,
  /** Name of a member. */
  member?: (id: string) => string,
): string[] {
  const texts = t.automations.runs;
  const state = stateOf(passage);
  return [
    ...(state === "waiting" ? [texts.until(moment(passage.due_at!))] : []),
    ...(state === "failed" ? [failureText(passage)] : []),
    ...filledTexts(passage.made ? [passage.made] : []),
    ...(passage.sent ? [texts.sent(named(passage.sent.labels))] : []),
    ...(passage.launched ? [texts.launched(named(passage.launched.labels))] : []),
    ...(passage.computed ? [t.workflows.told.computed(named(passage.computed.service), passage.computed.version)] : []),
    ...chosenTexts(passage.chosen ?? [], member),
    ...(passage.kept ? [texts.kept(named(passage.kept))] : []),
    ...(passage.example ? [t.workflows.calls.example] : []),
  ];
}

/** Why a run ended before its end. `null` if it did not. */
export function endText({ outcome, reason }: { outcome: string | null; reason: JsonValue | null }): string | null {
  const texts = t.automations.runs;
  if (outcome !== "failed" && outcome !== "stopped") return null;
  if (!reason) return texts.byAdministrator;
  return textOf(reason as unknown as Reason) ?? t.workflows.calls.unknown;
}

/** One that did not go as foreseen is read first, as one in progress. */
export const isOpen = ({ outcome }: Pick<AutomationRun, "outcome">, rank: number) =>
  outcome !== "done" || rank === 0;
