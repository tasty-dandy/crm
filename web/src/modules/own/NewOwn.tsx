import { useRef, useState } from "react";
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
import { apiOf, targetOf, titleOf } from "../records/kind.ts";
import { RecordLockNote, useRecordLock } from "../records/lock.tsx";
import { useOwnerOptions } from "../records/owner.tsx";
import { useRecordChange } from "../records/queries.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { valuesOf } from "../schemas/values.ts";
import { AddingNote } from "../workflows/AddingNote.tsx";
import { useAdding } from "../workflows/adding.ts";
import type { OwnKind } from "./kind.ts";

/** Only asks for the minimum. The rest is completed on the record. */
export function NewOwn({ kind }: { kind: OwnKind }) {
  usePageTitle(t.own.list.create);
  const { path } = useTenant();
  const schemas = useSchemas();
  return (
    <div className="stack">
      <BackLink to={path(kind.path)}>{titleOf(kind)}</BackLink>
      <div className="page-title">
        <IconTile icon={kind.icon} color={kind.color} size="large" />
        <h1>{t.own.list.create}</h1>
      </div>
      {schemas.data ? (
        <WithPresets target={targetOf(kind)}>
          {(presets) => <Form kind={kind} schemas={schemas.data} presets={presets} />}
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
}: {
  kind: OwnKind;
  schemas: ExtendedSchema[];
  presets: AvailablePreset[];
}) {
  const { tenant, user, api, path } = useTenant();
  const start = useStart({ target: targetOf(kind), schemas, presets, usual: { name: "" } });
  const { draft, set, asked } = start;
  const [owner, setOwner] = useState(user.id);
  const owners = useOwnerOptions(kind, user.id);
  const form = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(start.typed, form);
  const adding = useAdding(kind.one);
  const create = useRecordChange(
    kind,
    (input: OwnRecordInput) =>
      adding.create(() => api<ExtendedOwnRecord>("POST", apiOf(kind), input)),
    (record) => unsaved.leave(adding.back ?? path(`${kind.path}/${record.id}`), { replace: true }),
    unsaved.release,
  );
  useFocusOnRefusal(create.error, form);
  const locked = useRecordLock(kind);
  return (
    <form
      ref={form}
      className="card form stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (create.isPending || locked) return;
        create.mutate({
          name: draft.name,
          assigned_user_id: owner || null,
          extended: valuesOf(asked, start.extended, schemas),
        });
      }}
    >
      {locked && <RecordLockNote what={t.own.toCreate} />}
      <AddingNote adding={adding} />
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
      <p className="muted">{t.own.restLater}</p>
      <Refusal kind={kind} error={create.error} fields={asked} />
      <div className="row">
        <Button type="submit" primary locked={locked} busy={create.isPending}>
          {t.own.create}
        </Button>
        <LinkButton to={adding.back ?? path(kind.path)}>{t.common.cancel}</LinkButton>
      </div>
      {unsaved.dialog}
    </form>
  );
}
