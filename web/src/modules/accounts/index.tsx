import type { ScreenModule } from "../../core/module.ts";
import { AccountList } from "./AccountList.tsx";
import { AccountPage } from "./AccountPage.tsx";
import { AccountProperties } from "./AccountProperties.tsx";
import { EditAccount } from "./EditAccount.tsx";
import { NewAccount } from "./NewAccount.tsx";
import { READ } from "./queries.ts";

/** Client companies. */
export const accounts: ScreenModule = {
  menu: [
    { path: "comptes", label: "Comptes", icon: "building", color: "blue", permission: READ },
    { path: "proprietes", label: "Propriétés", icon: "sliders", color: "purple" },
  ],
  routes: [
    { path: "comptes", element: <AccountList /> },
    { path: "comptes/nouveau", element: <NewAccount /> },
    { path: "comptes/:id", element: <AccountPage /> },
    { path: "comptes/:id/modifier", element: <EditAccount /> },
    { path: "proprietes", element: <AccountProperties /> },
  ],
};
