/** Has a record go on although what its step expects is not there: why, and what lacks. */
import { useRef, useState } from "react";
import type { FollowedWorkflow } from "../../api/types/FollowedWorkflow.ts";
import type { ForcedWay } from "../../api/types/ForcedWay.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, Radios, TextInput } from "../../ui/controls.tsx";
import type { RecordKind } from "../records/kind.ts";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import { useForce } from "./queries.ts";
import { unmetText } from "./words.ts";

/** « Forcer « Clôturer » ». Where it leads is chosen then, if there are several steps. */
export function forceName(ways: ForcedWay[]): string {
  const texts = t.workflows.force;
  const { button, to } = ways[0]!;
  if (button) return texts.button(named(button));
  return ways.length > 1 ? texts.some : texts.way(named(to));
}

export interface Forced {
  /** The cases of the same event, one at least. */
  ways: ForcedWay[];
  /** Where the record was when it was asked. */
  at: Pick<FollowedWorkflow, "id" | "step" | "entered_at">;
}

export function ForceDialog({
  kind,
  forced: { ways, at },
  onClose,
}: {
  kind: RecordKind<string>;
  forced: Forced;
  onClose: () => void;
}) {
  const texts = t.workflows.force;
  const [reason, setReason] = useState("");
  const [chosen, setChosen] = useState(ways[0]!.transition);
  const way = ways.find(({ transition }) => transition === chosen) ?? ways[0]!;
  const force = useForce(kind, onClose);
  const form = useRef<HTMLFormElement>(null);
  useFocusOnRefusal(force.error, form);
  const problem = problemOf(force.error, "reason");
  const { id, step, entered_at } = at;
  return (
    <Dialog title={texts.sure(forceName(ways))} onClose={onClose}>
      <form
        ref={form}
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (force.isPending) return;
          force.mutate({ id, step, entered_at, transition: way.transition, reason });
        }}
      >
        {ways.length > 1 && (
          <Radios
            label={texts.arrival}
            value={String(way.transition)}
            onChange={(transition) => setChosen(Number(transition))}
            options={ways.map(({ transition, to }) => ({
              value: String(transition),
              label: named(to),
            }))}
          />
        )}
        <p>
          {way.unmet.first ? texts.notTaken : texts.unmet}
          {t.common.colon}
          {/* The sentence written for people says it better than the settings, but it is about
              all the cases. */}
          {way.otherwise && ways.length === 1 && !way.unmet.first
            ? named(way.otherwise)
            : unmetText(way.unmet)}
        </p>
        <TextInput
          label={texts.reason}
          help={texts.reasonHelp}
          maxLength={255}
          value={reason}
          onChange={(value) => {
            setReason(value);
            if (problem) force.reset();
          }}
          error={problem}
        />
        {!problem && <ErrorNote error={force.error} />}
        <div className="row">
          <Button type="submit" primary busy={force.isPending}>
            {texts.submit}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
