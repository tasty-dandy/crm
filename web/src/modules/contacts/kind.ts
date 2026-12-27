import type { RecordKind } from "../records/kind.ts";

export type ContactField = "first_name" | "last_name" | "email" | "phone" | "mobile";

export const CONTACTS: RecordKind<ContactField> = {
  name: "contacts",
  one: "contact",
  values: "contacts.extended_values",
  path: "contacts",
  icon: "person",
  color: "pink",
  labels: {
    first_name: "Prénom",
    last_name: "Nom",
    email: "E-mail",
    phone: "Téléphone",
    mobile: "Mobile",
  },
  required: ["last_name"],
  texts: {
    all: "Contacts",
    edit: "Modifier le contact",
    readOnly: "Pour modifier les contacts",
    archived: "Contact archivé.",
    nowArchived: "Le contact est maintenant archivé.",
    nowRestored: "Le contact est restauré.",
    unknown: "Contact introuvable",
    unknownHelp: "Vérifiez l'adresse, ou cherchez le contact dans la liste.",
  },
};

export const JOB_TITLE = "Fonction";

/** Input types of its fields: a phone shows the right keyboard. */
export const INPUT_TYPES: Record<ContactField, string> = {
  first_name: "text",
  last_name: "text",
  // Checked by the server, which explains what is wrong.
  email: "text",
  phone: "tel",
  mobile: "tel",
};

export function fullName({
  first_name,
  last_name,
}: {
  first_name: string | null;
  last_name: string;
}): string {
  return first_name ? `${first_name} ${last_name}` : last_name;
}
