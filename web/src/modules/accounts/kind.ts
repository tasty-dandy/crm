import type { Status } from "../../api/types/Status.ts";
import type { RecordKind } from "../records/kind.ts";

export const STATUSES: Record<Status, string> = {
  prospect: "Prospect",
  customer: "Client",
  inactive: "Inactif",
};
export const STATUS_OPTIONS = Object.entries(STATUSES).map(([value, label]) => ({ value, label }));

export type AccountField =
  | "name"
  | "status"
  | "assigned_user_id"
  | "industry"
  | "website"
  | "registration_number"
  | "vat_number"
  | "parent_id";

export const ACCOUNTS: RecordKind<AccountField> = {
  name: "accounts",
  one: "account",
  values: "accounts.account_extended_values",
  path: "comptes",
  icon: "building",
  color: "blue",
  labels: {
    name: "Nom",
    status: "Statut",
    assigned_user_id: "Responsable",
    industry: "Secteur",
    website: "Site web",
    registration_number: "SIREN",
    vat_number: "Numéro de TVA",
    parent_id: "Groupe",
  },
  required: ["name", "status"],
  opaque: ["parent_id"],
  past: { phone: "Téléphone" },
  texts: {
    all: "Comptes",
    edit: "Modifier le compte",
    readOnly: "Pour modifier les comptes",
    archived: "Compte archivé.",
    nowArchived: "Le compte est maintenant archivé.",
    nowRestored: "Le compte est restauré.",
    unknown: "Compte introuvable",
    unknownHelp: "Vérifiez l'adresse, ou cherchez le compte dans la liste.",
  },
};
