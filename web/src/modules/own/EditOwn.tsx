import { Select } from "../../ui/controls.tsx";
import { EditRecord, type FormTools } from "../records/EditRecord.tsx";
import { useMemberNames, useOwnerOptions } from "../records/owner.tsx";
import type { OwnDetail, OwnField, OwnKind } from "./kind.ts";
import { ownWords } from "./supplied.tsx";

export function EditOwn({ kind }: { kind: OwnKind }) {
  const member = useMemberNames();
  return (
    <EditRecord<OwnField, OwnDetail>
      kind={kind}
      nameOf={({ name }) => name}
      own={ownWords(member)}
    >
      {(form) => <Fields kind={kind} {...form} />}
    </EditRecord>
  );
}

function Fields({
  kind,
  base,
  draft,
  set,
  text,
  problem,
}: FormTools<OwnField, OwnDetail> & { kind: OwnKind }) {
  const owners = useOwnerOptions(kind, base.assigned_user_id);
  return (
    <>
      {text("name")}
      <Select
        label={kind.labels.assigned_user_id}
        value={draft.assigned_user_id}
        onChange={(owner) => set("assigned_user_id", owner)}
        options={owners}
        error={problem("assigned_user_id")}
      />
    </>
  );
}
