import type { ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { menuItemOf } from "../records/kind.ts";
import { MERGE } from "../records/merging/address.ts";
import { MergePage } from "../records/merging/MergePage.tsx";
import { addressesOfList } from "../schemas/objects/place.ts";
import { AccountContacts } from "./AccountContacts.tsx";
import { ContactList } from "./ContactList.tsx";
import { ContactPage } from "./ContactPage.tsx";
import { EditContact } from "./EditContact.tsx";
import { CONTACTS } from "./kind.ts";
import { NewContact } from "./NewContact.tsx";
import { supplied, Told } from "./supplied.tsx";

/** The people of the client companies. */
export const contacts: ScreenModule = {
  menu: () => [menuItemOf(CONTACTS)],
  routes: [
    { path: "contacts", element: <ContactList /> },
    { path: "contacts/nouveau", element: <NewContact /> },
    { path: "contacts/:id", element: <ContactPage /> },
    { path: "contacts/:id/modifier", element: <EditContact /> },
    { path: `contacts/:id/${MERGE}`, element: <MergePage kind={CONTACTS} /> },
  ],
  successor: { contact: (count) => t.contacts.list.count(count) },
  objects: {
    contact: {
      icon: CONTACTS.icon,
      color: CONTACTS.color,
      path: (id) => `${CONTACTS.path}/${id}`,
      list: CONTACTS.path,
      page: () => t.contacts.page,
    },
    email_type: { icon: "mail", color: "teal", ...addressesOfList("contact", "contacts.email_types") },
    phone_type: { icon: "phone", color: "green", ...addressesOfList("contact", "contacts.phone_types") },
  },
  supplied: { "contacts.contacts": AccountContacts, ...supplied },
  told: { contact: Told },
};
