/** A new record is the same as an archived one: the person chooses what to do. Nothing is saved yet. */
import { useState } from "react";
import { ApiError } from "../../api/error.ts";
import type { ArchivedTwin } from "../../api/types/ArchivedTwin.ts";
import type { RecordCopy } from "../../api/types/RecordCopy.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { enumeration } from "../../i18n/words.ts";
import { Button, Dialog, Radios } from "../../ui/controls.tsx";
import { dayAndYearOf } from "../../ui/format.ts";
import { actionOf, useRecordActions } from "./actions.tsx";
import { apiOf, type RecordKind } from "./kind.ts";
import { useRecordChange } from "./queries.ts";
import { Refusal } from "./Refusal.tsx";

type Kind = RecordKind<string>;

/** What a new record takes from an archived one. */
export interface Copied {
  twin: ArchivedTwin;
  copy: RecordCopy;
}

/** To add to the address where a record is made: whether to ask first, and what to copy. */
export const askedOf = (copied: Copied | null) =>
  copied ? `?rows_of=${copied.twin.id}` : "?ask=true";

const twinsOf = (error: unknown) =>
  error instanceof ApiError && error.reason?.reason === "archived_twins"
    ? error.reason.twins
    : null;

interface Props {
  kind: Kind;
  /** Why the record was not created. */
  error: unknown;
  onCreate: () => void;
  onCopy: (copied: Copied) => void | Promise<void>;
  /** Does what is done with a new record, once the archived one is back. */
  restored: (restore: () => Promise<{ id: string }>) => Promise<{ id: string }>;
  onRestored: (record: { id: string }) => void;
  onClose: () => void;
}

export function ArchivedTwins({ error, ...props }: Props) {
  const twins = twinsOf(error);
  return twins && twins.length > 0 && <Asked twins={twins} {...props} />;
}

function Asked({
  kind,
  twins,
  onCreate,
  onCopy,
  restored,
  onRestored,
  onClose,
}: Omit<Props, "error"> & { twins: ArchivedTwin[] }) {
  const { api, perform } = useTenant();
  const [chosen, setChosen] = useState(twins[0]!.id);
  const [abandoning, setAbandoning] = useState(false);
  const twin = twins.find(({ id }) => id === chosen) ?? twins[0]!;
  const restoring = actionOf(useRecordActions(kind, twin.id).data, "restore");
  const copy = useAction({
    mutationFn: async () => {
      const copy = await api<RecordCopy>("GET", `/schemas/copies/${twin.target}/${twin.id}`);
      await onCopy({ twin, copy });
    },
    onDone: onClose,
  });
  const restore = useRecordChange(
    kind,
    (action: ScreenAction) =>
      restored(async () => {
        await perform(action, "POST", `${apiOf(kind)}/${twin.id}/restore`);
        return { id: twin.id };
      }),
    onRestored,
  );
  const texts = t.duplicates;
  const busy = copy.isPending || restore.isPending;
  const about = ({ archived_at, archived_by }: ArchivedTwin) =>
    texts.archivedOn(dayAndYearOf(archived_at), archived_by);
  const same = (one: ArchivedTwin) => texts.same(enumeration(one.fields.map(named)));
  if (abandoning && restoring) {
    return (
      <Dialog title={texts.abandon} onClose={() => setAbandoning(false)}>
        <p>{texts.abandonHelp}</p>
        <Refusal kind={kind} error={restore.error} fields={[]} />
        <div className="row">
          <Button primary writes busy={restore.isPending} onClick={() => restore.mutate(restoring)}>
            {texts.restore}
          </Button>
          <Button onClick={() => setAbandoning(false)}>{t.common.cancel}</Button>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog title={texts.archived} onClose={onClose}>
      {twins.length === 1 ? (
        <p>
          <strong>{twin.name}</strong>, {about(twin)}. {same(twin)}.
        </p>
      ) : (
        <Radios
          label={texts.which}
          value={twin.id}
          onChange={setChosen}
          options={twins.map((one) => ({
            value: one.id,
            label: one.name,
            help: `${about(one)}. ${same(one)}.`,
          }))}
        />
      )}
      <ul className="stack">
        {[
          [texts.anyway, texts.anywayHelp],
          [texts.copy, texts.copyHelp],
          ...(restoring && !restoring.off ? [[texts.restore, texts.restoreHelp]] : []),
        ].map(([name, help]) => (
          <li key={name}>
            <strong>{name}</strong>
            <br />
            <span className="muted">{help}</span>
          </li>
        ))}
      </ul>
      <Refusal kind={kind} error={copy.error} fields={[]} />
      <div className="row">
        <Button primary locked={busy} onClick={onCreate}>
          {texts.anyway}
        </Button>
        <Button busy={copy.isPending} onClick={() => copy.mutate()}>
          {texts.copy}
        </Button>
        {restoring && !restoring.off && (
          <Button locked={busy} onClick={() => setAbandoning(true)}>
            {texts.restore}
          </Button>
        )}
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

/** What was copied into the form, and what the record will have besides. `along`: with no field. */
export function CopiedNote({ copied, along = [] }: { copied: Copied | null; along?: string[] }) {
  if (!copied) return null;
  const { twin, copy } = copied;
  const others = [...along, ...copy.parts.map(({ names, count }) => `${named(names)} (${count})`)];
  return (
    <output className="banner info">
      <span className="stack tight">
        <span>{t.duplicates.copied(twin.name)}</span>
        {others.length > 0 && <span>{t.duplicates.along(enumeration(others))}</span>}
        {copy.left_out.length > 0 && (
          <span>{t.duplicates.leftOut(enumeration(copy.left_out.map(named)))}</span>
        )}
      </span>
    </output>
  );
}
