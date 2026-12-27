import type { AddressKind } from "../../api/types/AddressKind.ts";
import type { Status } from "../../api/types/Status.ts";

export const STATUSES: Record<Status, string> = {
  prospect: "Prospect",
  customer: "Client",
  inactive: "Inactif",
};
export const STATUS_OPTIONS = Object.entries(STATUSES).map(([value, label]) => ({ value, label }));

export const ADDRESS_KINDS: Record<AddressKind, string> = {
  billing: "Facturation",
  shipping: "Livraison",
  other: "Autre",
};

/** The account's own editable fields, in the order of the form. */
export const OWN_FIELDS = {
  name: "Nom",
  status: "Statut",
  assigned_user_id: "Responsable",
  industry: "Secteur",
  phone: "Téléphone",
  website: "Site web",
  registration_number: "SIREN",
  vat_number: "Numéro de TVA",
  parent_id: "Groupe",
} as const;
export type OwnField = keyof typeof OWN_FIELDS;
export const OWN_KEYS = Object.keys(OWN_FIELDS) as OwnField[];
