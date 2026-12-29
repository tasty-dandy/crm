import type { ScreenModule } from "../../core/module.ts";
import { menuItemOf } from "../records/kind.ts";
import { TypeList } from "../schemas/TypeList.tsx";
import { AccountContacts } from "./AccountContacts.tsx";
import { CHANNELS } from "./channels.ts";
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
  objects: {
    contact: {
      icon: CONTACTS.icon,
      color: CONTACTS.color,
      path: (id) => `${CONTACTS.path}/${id}`,
    },
    email_type: { icon: "mail", color: "teal", path: () => "objets" },
    phone_type: { icon: "phone", color: "green", path: () => "objets" },
  },
  lists: () => CHANNELS.map(({ types }) => <TypeList key={types.path} list={types} />),
  sections: { accounts: AccountContacts },
};
