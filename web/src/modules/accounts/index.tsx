import type { ScreenModule } from "../../core/module.ts";
import { AccountList } from "./AccountList.tsx";
import { AccountPage } from "./AccountPage.tsx";
import { AddressTypes } from "./AddressTypes.tsx";
import { EditAccount } from "./EditAccount.tsx";
import { NewAccount } from "./NewAccount.tsx";
import { READ } from "./queries.ts";

/** Client companies. */
export const accounts: ScreenModule = {
  menu: [
    { path: "comptes", label: "Comptes", icon: "building", color: "blue", permission: READ },
  ],
  routes: [
    { path: "comptes", element: <AccountList /> },
    { path: "comptes/nouveau", element: <NewAccount /> },
    { path: "comptes/:id", element: <AccountPage /> },
    { path: "comptes/:id/modifier", element: <EditAccount /> },
  ],
  settings: AddressTypes,
};
