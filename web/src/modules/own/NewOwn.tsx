import { useRef, useState } from "react";
import { useSearchParams } from "react-router";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { ExtendedOwnRecord } from "../../api/types/ExtendedOwnRecord.ts";
import type { OwnRecordInput } from "../../api/types/OwnRecordInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import { ArchivedTwins, askedOf, CopiedNote, type Copied } from "../records/ArchivedTwins.tsx";
import { apiOf, targetOf, titleOf } from "../records/kind.ts";
import { type Origin, originOf } from "../records/linked.ts";
import { type New, WithNew } from "../records/actions.tsx";
import { RecordLockNote } from "../records/lock.tsx";
import { useOwnerOptions } from "../records/owner.tsx";
import { useRecordChange } from "../records/queries.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { SpecializationParts, useNewSpecializations } from "../records/specializations.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { valuesOf } from "../schemas/values.ts";
import { AddingNote } from "../workflows/AddingNote.tsx";
import { useAdding } from "../workflows/adding.ts";
import type { OwnKind } from "./kind.ts";

/**
 * Only asks for the minimum. The rest is completed on the record. Someone who comes from the
 * screen of another one goes back there.
 */
export function NewOwn({ kind }: { kind: OwnKind }) {
  usePageTitle(t.own.list.create);
  const { path } = useTenant();
  const schemas = useSchemas();
  const [params] = useSearchParams();
  const [origin] = useState(() => originOf(params));
  return (
    <div className="stack">
      {origin ? (
        <BackLink to={path(origin.back)}>{t.pages.back}</BackLink>
      ) : (
        <BackLink to={path(kind.path)}>{titleOf(kind)}</BackLink>
      )}
      <div className="page-title">
        <IconTile icon={kind.icon} color={kind.color} size="large" />
        <h1>{t.own.list.create}</h1>
      </div>
      {schemas.data ? (
        <WithPresets target={targetOf(kind)}>
          {(presets) => (
            <WithNew kind={kind}>
              {(made) => (
                <Form
                  kind={kind}
                  schemas={schemas.data}
                  presets={presets}
                  made={made}
                  origin={origin}
                />
              )}
            </WithNew>
          )}
        </WithPresets>
      ) : schemas.error ? (
        <LoadFailure error={schemas.error} retry={() => void schemas.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Form({
  kind,
  schemas,
  presets,
  made: { create: action, usual },
  origin,
}: {
  kind: OwnKind;
  schemas: ExtendedSchema[];
  presets: AvailablePreset[];
  made: New;
  origin: Origin | null;
}) {
  const { tenant, user, perform, path } = useTenant();
  const link = origin?.link;
  const start = useStart({
    target: targetOf(kind),
    schemas,
    presets,
    usual: { name: usual("name") },
    ...(link && { given: { [link.field]: link.record } }),
  });
  const { draft, set, asked } = start;
  const [owner, setOwner] = useState(usual("assigned_user_id"));
  const owners = useOwnerOptions(kind, user.id);
  const input: OwnRecordInput = {
    name: draft.name,
    assigned_user_id: owner || null,
    extended: valuesOf(start.asked, start.extended, schemas),
    specializations: {},
  };
  const specialized = useNewSpecializations({ kind, schemas, record: input });
  const form = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(start.typed || specialized.typed, form);
  const adding = useAdding(kind.one, action);
  const back = adding.back ?? (origin && path(origin.back));
  const [copied, setCopied] = useState<Copied | null>(null);
  const leave = ({ id }: { id: string }) =>
    unsaved.leave(back ?? path(`${kind.path}/${id}`), { replace: true });
  const create = useRecordChange(
    kind,
    (asked: string) =>
      adding.create(async () => {
        const sent = await specialized.sent(input);
        return perform<ExtendedOwnRecord>(action, "POST", apiOf(kind) + asked, sent);
      }),
    leave,
    unsaved.release,
  );
  useFocusOnRefusal(create.error, form);
  const locked = action.off !== null;
  return (
    <form
      ref={form}
      className="card form stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (create.isPending || locked) return;
        create.mutate(askedOf(copied));
      }}
    >
      {locked && <RecordLockNote what={t.own.toCreate} />}
      <AddingNote adding={adding} />
      <CopiedNote copied={copied} />
      {start.choice}
      <TextInput
        label={kind.labels.name}
        required
        value={draft.name}
        onChange={(name) => set({ name })}
        error={problemOf(create.error, "name")}
      />
      <Select
        label={kind.labels.assigned_user_id}
        help={t.records.youByDefault}
        value={owner}
        onChange={setOwner}
        options={owners}
        error={problemOf(create.error, "assigned_user_id")}
      />
      <ExtendedInput
        fields={asked}
        drafts={start.extended}
        onChange={start.setExtended}
        schemas={schemas}
        error={create.error}
        path="extended"
        help={t.own.askedForEach(tenant.name)}
      />
      <SpecializationParts of={specialized} refused={create.error} />
      <p className="muted">{t.own.restLater}</p>
      <Refusal
        kind={kind}
        error={create.error}
        fields={asked}
        specializations={specialized.all}
      />
      <div className="row">
        <Button type="submit" primary locked={locked} busy={create.isPending}>
          {t.own.create}
        </Button>
        <LinkButton to={back ?? path(kind.path)}>{t.common.cancel}</LinkButton>
      </div>
      <ArchivedTwins
        kind={kind}
        error={create.error}
        onCreate={() => create.mutate("")}
        onCopy={(copied) => {
          start.complete({ fields: copied.copy.values, extended: copied.copy.extended });
          specialized.complete(copied.copy);
          setCopied(copied);
        }}
        restored={adding.create}
        onRestored={(record) => {
          unsaved.release();
          leave(record);
        }}
        onClose={create.reset}
      />
      {unsaved.dialog}
    </form>
  );
}
