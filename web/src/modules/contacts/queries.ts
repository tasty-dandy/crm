import { useQueryClient } from "@tanstack/react-query";
import type { LinkInput } from "../../api/types/LinkInput.ts";
import type { LinkUpdate } from "../../api/types/LinkUpdate.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { ACCOUNTS } from "../accounts/kind.ts";
import { useRecordChange } from "../records/queries.ts";
import { CONTACTS } from "./kind.ts";

interface Link extends Omit<LinkInput, "specializations"> {
  contactId: string;
  /** Asked for once it is saved. */
  specializations: () => Promise<LinkInput["specializations"]>;
}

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
      async ({ contactId, ...link }: Link) => {
        const body: LinkInput = { ...link, specializations: await link.specializations() };
        return perform(action, "POST", path(contactId), body);
      },
      onDone,
      onSaved,
    ),
    update: useRecordChange(
      CONTACTS,
      async ({ contactId, account_id, ...link }: Link) => {
        const body: LinkUpdate = { ...link, specializations: await link.specializations() };
        return perform(action, "PUT", path(contactId, account_id), body);
      },
      onDone,
      onSaved,
    ),
    remove: useRecordChange(
      CONTACTS,
      ({ contactId, accountId, query }: { contactId: string; accountId: string; query: string }) =>
        perform(action, "DELETE", path(contactId, accountId) + query),
      onDone,
      onSaved,
    ),
  };
}
