import { Fragment } from "react";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import { EditRecord } from "../records/EditRecord.tsx";
import { keysOf } from "../records/kind.ts";
import { type ContactField, CONTACTS, fullName, INPUT_TYPES } from "./kind.ts";

export function EditContact() {
  return (
    <EditRecord<ContactField, ContactDetail> kind={CONTACTS} nameOf={fullName}>
      {({ text }) =>
        keysOf(CONTACTS).map((key) => <Fragment key={key}>{text(key, INPUT_TYPES[key])}</Fragment>)
      }
    </EditRecord>
  );
}
