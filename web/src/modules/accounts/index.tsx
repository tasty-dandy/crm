import type { Status } from "../../api/types/Status.ts";
import type { ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { menuItemOf } from "../records/kind.ts";
import { MERGE } from "../records/merging/address.ts";
import { MergePage } from "../records/merging/MergePage.tsx";
import { addressesOfList } from "../schemas/objects/place.ts";
import { AccountList } from "./AccountList.tsx";
import { AccountPage } from "./AccountPage.tsx";
import { EditAccount } from "./EditAccount.tsx";
import { NewAccount } from "./NewAccount.tsx";
import { ACCOUNTS } from "./kind.ts";
import { supplied, Told } from "./supplied.tsx";

/** Client companies. */
export const accounts: ScreenModule = {
  menu: () => [menuItemOf(ACCOUNTS)],
  routes: [
    { path: "comptes", element: <AccountList /> },
    { path: "comptes/nouveau", element: <NewAccount /> },
    { path: "comptes/:id", element: <AccountPage /> },
    { path: "comptes/:id/modifier", element: <EditAccount /> },
    { path: `comptes/:id/${MERGE}`, element: <MergePage kind={ACCOUNTS} /> },
  ],
  successor: { account: (count) => t.accounts.list.count(count) },
  objects: {
    account: {
      icon: ACCOUNTS.icon,
      color: ACCOUNTS.color,
      path: (id) => `${ACCOUNTS.path}/${id}`,
      list: ACCOUNTS.path,
      page: () => t.accounts.page,
      value: (field, value) =>
        field === "status" ? t.accounts.statuses[value as Status] : undefined,
    },
    industry: { icon: "tree", color: "green", ...addressesOfList("account", "accounts.industries") },
    address_type: { icon: "pin", color: "pink", ...addressesOfList("account", "accounts.address_types") },
    legal_form: { icon: "building", color: "blue", ...addressesOfList("account", "accounts.legal_forms") },
  },
  supplied,
  told: { account: Told },
};
