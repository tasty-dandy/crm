import { Fragment } from "react";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import { Select } from "../../ui/controls.tsx";
import { EditRecord, type FormTools } from "../records/EditRecord.tsx";
import { useMemberNames, useOwnerOptions } from "../records/owner.tsx";
import { ownWords } from "./changes.ts";
import { type ContactField, CONTACTS, fullName, NAMES } from "./kind.ts";

export function EditContact() {
  const member = useMemberNames();
  return (
    <EditRecord<ContactField, ContactDetail>
      kind={CONTACTS}
      nameOf={fullName}
      own={ownWords({ member })}
    >
      {(form) => <Fields {...form} />}
    </EditRecord>
  );
}

function Fields({ base, draft, set, text, problem }: FormTools<ContactField, ContactDetail>) {
  const owners = useOwnerOptions(CONTACTS, base.assigned_user_id);
  return (
    <>
      {NAMES.map((key) => (
        <Fragment key={key}>{text(key)}</Fragment>
      ))}
      <Select
        label={CONTACTS.labels.assigned_user_id}
        value={draft.assigned_user_id}
        onChange={(owner) => set("assigned_user_id", owner)}
        options={owners}
        error={problem("assigned_user_id")}
      />
    </>
  );
}
