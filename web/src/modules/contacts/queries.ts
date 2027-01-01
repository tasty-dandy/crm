import { useQueryClient } from "@tanstack/react-query";
import type { LinkInput } from "../../api/types/LinkInput.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { ACCOUNTS } from "../accounts/kind.ts";
import { useRecordChange } from "../records/queries.ts";
import { CONTACTS } from "./kind.ts";

/** Links a contact to an account, changes it, or ends it: `action` tells which. */
export function useLinks(action: ScreenAction, onDone: () => void) {
  const { tenant, perform } = useTenant();
  const queryClient = useQueryClient();
  // With the first one, or without the last one, more or less can be done with the account.
  const onSaved = () =>
    void queryClient.invalidateQueries({ queryKey: [tenant.id, ACCOUNTS.name] });
  const path = (contactId: string, accountId = "") =>
    `/contacts/${contactId}/accounts${accountId && `/${accountId}`}`;
  return {
    add: useRecordChange(
      CONTACTS,
      ({ contactId, ...link }: LinkInput & { contactId: string }) =>
        perform(action, "POST", path(contactId), link),
      onDone,
      onSaved,
    ),
    update: useRecordChange(
      CONTACTS,
      ({ contactId, account_id, ...link }: LinkInput & { contactId: string }) =>
        perform(action, "PUT", path(contactId, account_id), link),
      onDone,
      onSaved,
    ),
    remove: useRecordChange(
      CONTACTS,
      ({ contactId, accountId }: { contactId: string; accountId: string }) =>
        perform(action, "DELETE", path(contactId, accountId)),
      onDone,
      onSaved,
    ),
  };
}
