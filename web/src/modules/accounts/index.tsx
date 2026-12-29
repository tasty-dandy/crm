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
  lists: () => (
    <>
      <TypeList list={ADDRESS_TYPES} />
      <Industries />
    </>
  ),
};
