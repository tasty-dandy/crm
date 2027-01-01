/** What other programs send to the company: who they are, their contracts, and what is about people. */
import { number, plural } from "../words.ts";

export default {
  title: "Services webhook",
  intro: "Un service webhook reçoit les données d'un autre logiciel et les donne à vos modules.",
  none: "Aucun service",
  add: "Ajouter un service",
  exposes: (count: number) =>
    count === 0 ? "Aucune méthode exposée" : plural(count, "méthode exposée", "méthodes exposées"),

  name: "Nom du service",
  example: "Exemple : Boutique en ligne",
  from: "Où est le contrat",
  address: "Adresse externe",
  space: "Contrats entrants",
  spaceHelp: "Les contrats que vous déposez ici peuvent servir à plusieurs services.",
  contractAddress: "Adresse du contrat",
  read: "Lire le contrat",
  reading: "Lecture…",
  contract: "Contrat",
  choose: "Choisissez un contrat",
  chooseFirst: "Choisissez d'abord un contrat.",
  emptySpace: "Aucun contrat pour l'instant. Déposez-en un.",
  deposit: "Déposer un contrat",
  depositHelp: "Un fichier JSON ou YAML, enregistré tout de suite.",
  nothingSaved: "Rien n'est enregistré.",
  usedBy: (services: string) => `Utilisé par ${services}`,
  unused: "Aucun service ne l'utilise",
  deleteContract: "Supprimer le contrat",

  methods: "Méthodes à exposer",
  expose: (method: string) => `Exposer ${method}`,
  count: (exposed: number, all: number) =>
    `${number(exposed)} sur ${number(all)} ${exposed > 1 ? "exposées" : "exposée"}`,
  lost: (names: string) => `Ce contrat n'a plus : ${names}. Ces choix seront retirés à l'enregistrement.`,
  reserved:
    "Ce contrat décrit des champs dont le nom est réservé au CRM, qui les ajoute lui-même à chaque message reçu :",

  structure: (method: string) => `Structure de ${method}`,
  quoted: (text: string) => `« ${text} »`,
  noBody: "Le contrat ne décrit aucune donnée JSON pour cette méthode.",
  onlyOne: (type: string) => `Cette méthode envoie une seule valeur : ${type}.`,
  property: "Propriété",
  model: (name: string) => `Modèle ${name}`,
  object: (path: string) => `Objet ${path}`,
  message: "Message",
  same: (model: string, many: boolean) => `comme ${model}${many ? " (liste)" : ""}`,
  also: (models: string) => `Avec aussi les propriétés de ${models}, décrites dans une autre partie.`,
  choice: "Une des formes possibles",
  required: "obligatoire",
  optional: "facultatif",
  kinds: {
    text: "texte",
    number: "nombre",
    integer: "nombre entier",
    boolean: "oui ou non",
    object: "objet",
    list: "liste",
  },
  formats: {
    "date-time": "date et heure",
    date: "date",
    time: "heure",
    email: "e-mail",
    uri: "adresse web",
    url: "adresse web",
    uuid: "identifiant",
  },
  wraps: { list: "liste", map: "par nom" },
  or: " ou ",
  orEmpty: ", peut être vide",
  unsaid: "type non précisé",

  personal: "RGPD",
  isPersonal: (what: string) => `RGPD : ${what}`,
  whole: "Tout ce modèle est traité comme personnel. Précisez plutôt les propriétés concernées.",
  shared: (model: string, methods: string) =>
    `Le modèle ${model} sert aussi à ${methods} : ses marques y sont reprises.`,
  clearing: (model: string) => `Retirer la marque RGPD : ${model} ?`,
  clears: (count: number): string =>
    count === 1 ? "Cette propriété ne sera plus marquée non plus :" : "Ces propriétés ne seront plus marquées non plus :",
  clear: "Retirer les marques",

  askDeletion: "Supprimer le service…",
  delete: "Supprimer le service",
  deletes: "Ses méthodes exposées et ses marques RGPD seront supprimées avec lui. On ne pourra pas revenir en arrière.",
};
