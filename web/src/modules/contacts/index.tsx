import type { ScreenModule } from "../../core/module.ts";
import { menuItemOf } from "../records/kind.ts";
import { AccountContacts } from "./AccountContacts.tsx";
import { ContactList } from "./ContactList.tsx";
import { ContactPage } from "./ContactPage.tsx";
import { EditContact } from "./EditContact.tsx";
import { CONTACTS } from "./kind.ts";
import { NewContact } from "./NewContact.tsx";

/** The people of the client companies. */
export const contacts: ScreenModule = {
  menu: () => [menuItemOf(CONTACTS)],
  routes: [
    { path: "contacts", element: <ContactList /> },
    { path: "contacts/nouveau", element: <NewContact /> },
    { path: "contacts/:id", element: <ContactPage /> },
    { path: "contacts/:id/modifier", element: <EditContact /> },
  ],
  sections: { accounts: AccountContacts },
};
