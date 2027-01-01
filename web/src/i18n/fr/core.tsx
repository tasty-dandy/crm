/** Signing in, choosing a company, its settings and those of the CRM. */
import type { ReactNode } from "react";
import { plural } from "../words.ts";

export default {
  tagline: "Vos comptes clients, au même endroit.",
  signInIntro: "Connectez-vous pour retrouver vos comptes clients.",
  signIn: "Connexion",
  signInAction: "Se connecter",
  signOut: "Se déconnecter",
  signInOtherwise: "Se connecter autrement",
  welcome: "Bienvenue",
  email: "E-mail",
  password: "Mot de passe",
  wrongPassword:
    "E-mail ou mot de passe incorrect. Après 10 essais, la connexion est bloquée 15 minutes.",
  lostPassword: "Mot de passe perdu ? Contactez le support du CRM.",
  otherServices:
    "Vous utilisez Google, Microsoft ou un autre service ? Saisissez votre e-mail, ou ouvrez l'adresse de votre entreprise.",
  unknownAddress: "Adresse inconnue",
  unknownAddressIntro: "Aucune entreprise n'utilise cette adresse.",
  unknownAddressHelp:
    "Vérifiez l'adresse que l'on vous a donnée, ou connectez-vous avec votre e-mail.",
  or: "ou",
  continueWith: (provider: string) => `Continuer avec ${provider}`,
  joinWith: (provider: string) => `Rejoindre avec ${provider}`,
  oneMoment: "Encore un instant.",
  backToSignIn: "Revenir à la connexion",

  install: "Installer le CRM",
  installIntro: "Créez votre compte. Vous serez l'administrateur.",
  yourName: "Votre nom",
  choosePassword: "Choisissez un mot de passe",
  passwordHelp: "12 caractères minimum.",
  createAccount: "Créer mon compte",
  goToSignIn: "Aller à la connexion",

  newHere: "Pas encore d'accès ?",
  signUpLink: "S'inscrire",
  signUp: "Créer votre accès",
  signUpIntro: "Vous créerez ensuite votre compte client.",
  signUpAction: "Créer mon accès",
  alreadySignedUp: "J'ai déjà un accès",
  helloNewCustomer: (name: string) => `Bonjour ${name}, créez votre compte client`,
  newCustomerIntro: "Il regroupera vos entreprises.",
  customerName: "Nom du compte client",
  createCustomer: "Créer le compte client",
  expectingTenant:
    "Vous deviez rejoindre une entreprise ? Demandez une invitation à son administrateur.",
  inPreparation: "En préparation",
  customerCreated:
    "Votre compte client est créé. Un administrateur du CRM doit maintenant lui donner un serveur et de l'espace.",
  comeBackLater: "Revenez ici ensuite : vous pourrez créer votre première entreprise.",
  signUps: "Inscriptions",
  validateEmails: "Valider les adresses e-mail",
  validateEmailsLocked:
    "Pas encore disponible : le CRM n'envoie pas d'e-mails. En attendant, toute personne qui s'inscrit entre sans que son adresse soit vérifiée.",

  invitation: "Invitation",
  invitationIntro: "Rejoignez votre équipe dans le CRM.",
  askNewLink: "Demandez un nouveau lien à la personne qui vous a invité.",
  join: (tenant: string) => `Rejoignez ${tenant}`,
  joinAction: (tenant: string) => `Rejoindre ${tenant}`,
  invitedAs: (profile: string) => `Vous êtes invité avec le profil « ${profile} ».`,
  invitationSentTo: "Invitation envoyée à",
  yourNameHelp: "Il apparaîtra à côté de vos modifications.",
  yourPassword: "Votre mot de passe",
  yourPasswordHelp: "Celui que vous utilisez déjà dans le CRM.",
  yourPasswordWrong: "Mot de passe incorrect.",

  chooseTenant: "Choisir une entreprise",
  hello: (name: string) => `Bonjour ${name}`,
  severalTenants: "Votre compte donne accès à plusieurs entreprises.",
  oneTenant: "Votre connexion donne accès à une entreprise.",
  noTenant: "Votre compte ne donne plus accès à aucune entreprise. Demandez une invitation.",
  where: "Où voulez-vous travailler ?",
  createTenant: "Créer une entreprise",
  administerCrm: "Administrer le CRM",
  tenantName: "Nom de l'entreprise",
  tenantNameHelp: "Vous réglerez ensuite ses langues, ses propriétés et ses adresses.",
  createThisTenant: "Créer l'entreprise",
  beingCreated: "Création en cours…",
  creationGoesOn: (tenant: string) =>
    `Vous entrerez dans ${tenant} dès qu'elle sera prête. Vous pouvez aussi fermer cette page : la création continue.`,
  creationFailed: "La création n'a pas abouti.",
  serverSilent: "Le serveur n'a pas répondu.",
  creationFailedHelp:
    "Rien n'est à ressaisir : le nom est gardé. Si cela se répète, prévenez l'administrateur du CRM.",
  giveUp: "Abandonner",

  mainMenu: "Menu principal",
  hideMenu: "Masquer le menu",
  showMenu: "Afficher le menu",
  changeTenant: (tenant: string) => `${tenant}, changer d'entreprise`,
  settings: "Réglages",
  language: "Langue",
  outOfReach: "Indisponible pour le moment",
  noAccess: "Accès impossible",
  noAccessIntro: "Votre connexion n'ouvre pas cette entreprise.",
  noAccessHelp: "Demandez une invitation à son administrateur, ou connectez-vous autrement.",
  copyGone: "Copie supprimée",
  copyGoneIntro: (name: string) => `La copie « ${name} » n'existe plus.`,
  copyGoneHelp: "Un administrateur de l'entreprise l'a supprimée. Votre travail dans les autres entreprises n'est pas touché.",
  seeMyTenants: "Voir mes entreprises",
  crashed: "Cette page a rencontré un problème",
  crashedHelp: "Ce n'est pas de votre fait. Rechargez la page, ou allez ailleurs. Ce qui n'était pas enregistré est perdu.",
  reload: "Recharger la page",
  crashDetails: "Détail technique, pour signaler le problème",
  unknownPage: "Page introuvable",
  unknownPageTitle: "Cette page n'existe pas",
  backHome: "Revenir à l'accueil",

  tenantTab: "Entreprise",
  settingsLocked: (tenant: string) =>
    `Ces réglages sont réservés aux administrateurs de ${tenant}.`,
  settingsSaved: "Réglages enregistrés.",
  nameHelp: "Le changer ne modifie pas l'adresse.",
  address: "Adresse dans le CRM",
  addressHelp: "Minuscules sans accent, chiffres et tirets.",
  referenceCountry: "Pays de référence",
  referenceCountryHelp: "Proposé par défaut pour chaque nouveau compte et chaque nouvelle adresse.",
  ownAddress: "Adresse web",
  noOwnAddress: "Aucun host n'est réglé pour l'instant. Il se choisit dans « Administrer le CRM ».",
  ownAddressWaiting: "Pas encore utilisée : l'adresse ci-dessus reste la bonne en attendant.",
  testAddress: "Tester",
  addressLeadsHere: "Cette adresse mène bien à ce CRM.",
  addressObstacles: {
    checking: "Pas encore vérifiée.",
    unreachable: "Rien ne répond à cette adresse. Son DNS ou son certificat reste à régler.",
    elsewhere: "Un autre site répond à cette adresse. Elle doit mener à ce CRM.",
    insecure: "L'adresse du CRM (CRM_PUBLIC_URL) doit être en https.",
    no_public_address: "L'adresse du CRM (CRM_PUBLIC_URL) n'est pas réglée.",
  },
  moving: (former: ReactNode) => (
    <>
      L'ancienne adresse, {former}, renverra vers la nouvelle. Les liens et favoris de vos collègues
      continueront de marcher.
    </>
  ),

  languages: "Langues",
  languagesHelp:
    "Chacun choisit la sienne parmi celles que vous cochez. Elle règle les textes, les dates et les nombres.",
  openLanguages: "Langues accessibles",
  reference: "Référence",
  referenceLanguage: "Langue de référence",
  referenceHelp: "Utilisée quand un nom que vous avez créé n'est pas traduit.",

  administration: "Administration",
  administrationIntro: "Les réglages communs à toutes les entreprises.",
  administrationRefused: "Cette page est réservée à l'administrateur du CRM.",
  siteAddress: "Adresse du site",
  myTenants: "Mes entreprises",
  host: "Host",
  hostHelp: (host: string) =>
    `Commun à toutes les entreprises. Chacune a son adresse devant : norelia.${host}, atelier-brun.${host}.`,
  noHostHelp: (general: string) =>
    `Commun à toutes les entreprises. Sans host, leur adresse est ${general}/norelia.`,
  hostActive: "Actif : ce host est utilisé.",
  hostChecking: (host: string) => `Vérification des adresses en .${host}…`,
  hostWaiting: "En attente.",
  hostObstacles: {
    unreachable: (host: string) =>
      `Rien ne répond encore aux adresses en .${host}. Leur DNS ou leur certificat reste à régler.`,
    elsewhere: (host: string) =>
      `Un autre site répond aux adresses en .${host}. Elles doivent mener à ce CRM.`,
    insecure: () => "L'adresse du CRM (CRM_PUBLIC_URL) doit être en https.",
    no_public_address: () => "L'adresse du CRM (CRM_PUBLIC_URL) n'est pas réglée.",
  },
  hostWaitingHelp:
    "Les entreprises gardent leur adresse actuelle. Le CRM vérifie chaque minute, et utilisera ce host dès qu'il sera prêt.",
  reservedNames: "Noms déjà utilisés par d'autres sites",
  reservedNamesHelp: "Aucune entreprise ne pourra les prendre.",
  newReservedName: "Nom à ajouter",
  reservedNameExample: "Exemple : doc",

  countries: "Pays",
  countriesHelp: "Commun à toutes les entreprises. Les comptes et les adresses choisissent leur pays dans cette liste.",
  searchCountries: "Pays, devise, culture, langue ou code",
  countryCount: (count: number) => plural(count, "pays", "pays"),
  noCountry: "Aucun pays ne correspond.",
  currencies: "Devises",
  noCurrency: "Aucune",
  cultures: "Cultures",
  cultureCount: (count: number) => plural(count, "culture", "cultures"),
  noCulture: "Aucune",
  cultureTag: "Culture",
  cultureLanguage: "Langue",
  holidays: "Jours fériés",
  showHolidays: "Voir les jours fériés",
  unknownHolidays: "Non connus",
  holidaysOf: (country: string) => `Jours fériés : ${country}`,
  previousYear: "Année précédente",
  nextYear: "Année suivante",
  previousMonth: "Mois précédent",
  nextMonth: "Mois suivant",
  daysOff: (count: number) => plural(count, "jour férié", "jours fériés"),
  kindCount: (kind: string, count: number) => `${kind} : ${count}`,
  /** After the count of those of the whole country. */
  regionalHolidays: (count: number) => `+ ${plural(count, "autre dans certaines régions", "autres dans certaines régions")}`,
  holidayKinds: { mandatory: "Obligatoire", optional: "Optionnel", worked: "Non chômé" },
  holidayKindHelp: {
    mandatory: "Jour chômé pour tous.",
    optional: "L'employeur peut choisir de ne pas le donner.",
    worked: "Fête sans jour de congé.",
  },
  ordinaryDay: "Jour ordinaire",
  noHoliday: "Aucune fête ce jour-là.",
  onlyRegions: (regions: string, count: number) =>
    `Seulement dans ${count === 1 ? "la région" : "les régions"} ${regions}.`,
  kindInRegions: (kind: string, regions: string, count: number) =>
    `${kind} dans ${count === 1 ? "la région" : "les régions"} ${regions}.`,
  insteadOf: (date: string) => `Fête du ${date}.`,
  offInstead: (date: string) => `Chômé le ${date} à la place.`,
  offInRegions: (date: string, regions: string, count: number) =>
    `Chômé le ${date} dans ${count === 1 ? "la région" : "les régions"} ${regions}.`,
  unpublishedHolidays: (names: string) => `Dates officielles pas encore publiées : ${names}.`,

  failedReactions: "Réactions en échec",
  failedReactionsHelp:
    "Le CRM n'a pas pu réagir à ces évènements, malgré plusieurs essais. Ceux de la même fiche attendent derrière.",
  tryAgain: "Réessayer",
  waitingBehind: (count: number) =>
    plural(count, "évènement attend derrière", "évènements attendent derrière"),
};
