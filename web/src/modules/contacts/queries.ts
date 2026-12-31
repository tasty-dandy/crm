import type { LinkInput } from "../../api/types/LinkInput.ts";
import { useTenant } from "../../core/tenant.ts";
import { useRecordChange } from "../records/queries.ts";
import { CONTACTS } from "./kind.ts";

/** Links a contact to an account, changes it, or ends it. */
export function useLinks(onDone: () => void) {
  const { api } = useTenant();
  const path = (contactId: string, accountId = "") =>
    `/contacts/${contactId}/accounts${accountId && `/${accountId}`}`;
  return {
    add: useRecordChange(
      CONTACTS,
      ({ contactId, ...link }: LinkInput & { contactId: string }) =>
        api("POST", path(contactId), link),
      onDone,
    ),
    update: useRecordChange(
      CONTACTS,
      ({ contactId, account_id, ...link }: LinkInput & { contactId: string }) =>
        api("PUT", path(contactId, account_id), link),
      onDone,
    ),
    remove: useRecordChange(
      CONTACTS,
      ({ contactId, accountId }: { contactId: string; accountId: string }) =>
        api("DELETE", path(contactId, accountId)),
      onDone,
    ),
  };
}
