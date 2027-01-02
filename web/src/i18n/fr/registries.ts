/** Registries where modules take services written in Rust. */
import { plural } from "../words.ts";

export default {
  title: "Registres",
  intro:
    "Les modules de toutes les entreprises peuvent y prendre des services en Rust. Rien ne vient d'ailleurs.",
  add: "Autoriser un registre",
  none: "Aucun registre autorisé",
  noneHelp:
    "Un registre est l'endroit où les développeurs publient leurs services en Rust. Autorisez-en un pour que les modules puissent s'en servir.",
  address: "Adresse",
  access: "Accès",
  usedBy: "Utilisé par",
  public: "Public",
  keyKept: "Clé enregistrée",
  withKey: "Avec une clé",
  services: (count: number) =>
    count === 0 ? "Aucun service" : plural(count, "service", "services"),
  silent: (count: number) =>
    plural(
      count,
      "entreprise ne répond pas : ses services ne sont pas comptés.",
      "entreprises ne répondent pas : leurs services ne sont pas comptés.",
    ),
  nameHelp: "C'est ce nom que les entreprises verront.",
  addressHelp:
    "Comme ghcr.io/exemple. Elle peut s'arrêter à un compte ou à un dossier : rien d'autre ne sera accepté.",
  username: "Nom d'accès",
  key: "Clé",
  keyHelp:
    "Une clé qui permet seulement de lire suffit. Elle est chiffrée et ne sera plus jamais affichée.",
  keyStays: "Laissez vide pour garder celle qui est enregistrée.",
  test: "Essayer",
  answers: "Le registre répond.",
  accepts: "Le registre répond et accepte la clé.",
  remove: "Retirer",
  removing: (name: string) => `Retirer « ${name} » ?`,
  removingHelp: "Plus aucun module ne pourra y prendre de service.",
  removeThis: "Retirer le registre",
  inUse: "Des services viennent de ce registre : il ne peut pas être retiré.",
  changes: "Ce qui a été fait",
  added: "Autorisé",
  changed: (what: string) => `Modifié : ${what}`,
  removed: "Retiré",
  parts: { name: "nom", address: "adresse", access: "accès" },
  by: (name: string, when: string) => (name ? `par ${name}, ${when}` : when),
};
