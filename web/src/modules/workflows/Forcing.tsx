/** Has a record go on although what its step expects is not there: why, and what lacks. */
import { useRef, useState } from "react";
import type { FollowedWorkflow } from "../../api/types/FollowedWorkflow.ts";
import type { ForcedWay } from "../../api/types/ForcedWay.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, TextInput } from "../../ui/controls.tsx";
import type { RecordKind } from "../records/kind.ts";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import { useForce } from "./queries.ts";
import { unmetText } from "./words.ts";

/** « Forcer « Clôturer » ». */
export const forceName = ({ button, to }: ForcedWay) =>
  button ? t.workflows.force.button(named(button)) : t.workflows.force.way(named(to));

export interface Forced {
  way: ForcedWay;
  /** Where the record was when it was asked. */
  at: Pick<FollowedWorkflow, "id" | "step" | "entered_at">;
}

export function ForceDialog({
  kind,
  forced: { way, at },
  onClose,
}: {
  kind: RecordKind<string>;
  forced: Forced;
  onClose: () => void;
}) {
  const texts = t.workflows.force;
  const [reason, setReason] = useState("");
  const force = useForce(kind, onClose);
  const form = useRef<HTMLFormElement>(null);
  useFocusOnRefusal(force.error, form);
  const problem = problemOf(force.error, "reason");
  const { id, step, entered_at } = at;
  return (
    <Dialog title={texts.sure(forceName(way))} onClose={onClose}>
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
        <p>
          {texts.unmet}
          {t.common.colon}
          {/* The sentence written for people says it better than the settings. */}
          {way.otherwise ? named(way.otherwise) : unmetText(way.unmet)}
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
