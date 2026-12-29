import type { Status } from "../../api/types/Status.ts";
import type { ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { menuItemOf } from "../records/kind.ts";
import { TypeList } from "../schemas/TypeList.tsx";
import { AccountList } from "./AccountList.tsx";
import { AccountPage } from "./AccountPage.tsx";
import { EditAccount } from "./EditAccount.tsx";
import { Industries } from "./Industries.tsx";
import { NewAccount } from "./NewAccount.tsx";
import { ACCOUNTS, ADDRESS_TYPES } from "./kind.ts";

/** Client companies. */
export const accounts: ScreenModule = {
  menu: () => [menuItemOf(ACCOUNTS)],
  routes: [
    { path: "comptes", element: <AccountList /> },
    { path: "comptes/nouveau", element: <NewAccount /> },
    { path: "comptes/:id", element: <AccountPage /> },
    { path: "comptes/:id/modifier", element: <EditAccount /> },
  ],
  successor: { account: (count) => t.accounts.successor(count) },
  objects: {
    account: {
      icon: ACCOUNTS.icon,
      color: ACCOUNTS.color,
      path: (id) => `${ACCOUNTS.path}/${id}`,
      value: (field, value) =>
        field === "status" ? t.accounts.statuses[value as Status] : undefined,
    },
    industry: { icon: "tree", color: "green", path: () => "objets" },
    address_type: { icon: "pin", color: "pink", path: () => "objets" },
  },
  lists: () => (
    <>
      <TypeList list={ADDRESS_TYPES} />
      <Industries />
    </>
  ),
};
