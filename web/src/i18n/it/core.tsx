import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const core: Texts["core"] = {
  tagline: "I Suoi clienti, in un unico posto.",
  signInIntro: "Acceda per ritrovare i Suoi clienti.",
  signIn: "Accesso",
  signInAction: "Accedi",
  signOut: "Esci",
  signInOtherwise: "Accedi in altro modo",
  welcome: "Benvenuto",
  email: "E-mail",
  password: "Password",
  wrongPassword: "E-mail o password errata. Dopo 10 tentativi l'accesso è bloccato per 15 minuti.",
  lostPassword: "Password dimenticata? Contatti l'assistenza del CRM.",
  otherServices: "Usa Google, Microsoft o un altro servizio? Apra l'indirizzo della Sua società.",
  unknownAddress: "Indirizzo sconosciuto",
  unknownAddressIntro: "Nessuna società usa questo indirizzo.",
  unknownAddressHelp: "Controlli l'indirizzo che Le è stato dato oppure acceda con la Sua e-mail.",
  or: "oppure",
  continueWith: (provider) => `Continua con ${provider}`,
  joinWith: (provider) => `Partecipa con ${provider}`,
  oneMoment: "Ancora un istante.",
  backToSignIn: "Torna all'accesso",

  install: "Installa il CRM",
  installIntro: "Crei il Suo accesso. Sarà Lei l'amministratore.",
  yourName: "Il Suo nome",
  choosePassword: "Scelga una password",
  passwordHelp: "Almeno 12 caratteri.",
  createAccount: "Crea il mio accesso",
  goToSignIn: "Vai all'accesso",

  invitation: "Invito",
  invitationIntro: "Raggiunga il Suo team nel CRM.",
  askNewLink: "Chieda un nuovo link alla persona che L'ha invitata.",
  join: (tenant) => `Entri in ${tenant}`,
  joinAction: (tenant) => `Entra in ${tenant}`,
  invitedAs: (role) => `Ha ricevuto un invito con il ruolo «${role}».`,
  invitationSentTo: "Invito inviato a",
  yourNameHelp: "Apparirà accanto alle Sue modifiche.",
  yourPassword: "La Sua password",
  yourPasswordHelp: "Quella che usa già nel CRM.",
  yourPasswordWrong: "Password errata.",

  chooseTenant: "Scegli una società",
  hello: (name) => `Buongiorno ${name}`,
  severalTenants: "Il Suo accesso apre più società.",
  oneTenant: "Il Suo accesso apre una società.",
  firstTenant: "Crei la Sua prima società per iniziare.",
  noTenant: "Il Suo accesso non apre più nessuna società. Chieda un invito.",
  where: "Dove vuole lavorare?",
  createTenant: "Crea una società",
  administerCrm: "Amministra il CRM",
  tenantName: "Nome della società",
  tenantNameHelp: "Da qui verrà ricavato il suo indirizzo nel CRM. Lei ne sarà l'amministratore.",
  createThisTenant: "Crea la società",
  beingCreated: "Creazione in corso…",
  creationGoesOn: (tenant) =>
    `Entrerà in ${tenant} appena sarà pronta. Può anche chiudere questa pagina: la creazione continua.`,
  creationFailed: "La creazione non è riuscita.",
  serverSilent: "Il server non ha risposto.",
  creationFailedHelp:
    "Non deve reinserire nulla: il nome è conservato. Se si ripete, avvisi l'amministratore del CRM.",
  giveUp: "Rinuncia",

  mainMenu: "Menu principale",
  changeTenant: (tenant) => `${tenant}, cambia società`,
  settings: "Impostazioni",
  language: "Lingua",
  outOfReach: "Non disponibile al momento",
  noAccess: "Accesso non possibile",
  noAccessIntro: "Il Suo accesso non apre questa società.",
  noAccessHelp: "Chieda un invito al suo amministratore oppure acceda in altro modo.",
  seeMyTenants: "Vedi le mie società",
  unknownPage: "Pagina non trovata",
  unknownPageTitle: "Questa pagina non esiste",
  backHome: "Torna alla pagina iniziale",

  tenantSettings: "Impostazioni della società",
  settingsLocked: (tenant) =>
    `Solo gli amministratori di ${tenant} possono cambiare queste impostazioni.`,
  settingsSaved: "Impostazioni salvate.",
  nameHelp: "Cambiarlo non modifica l'indirizzo.",
  address: "Indirizzo nel CRM",
  addressHelp: "Minuscole senza accenti, cifre e trattini.",
  moving: (former) => (
    <>
      Il vecchio indirizzo, {former}, porterà a quello nuovo. I link e i preferiti dei Suoi colleghi
      continueranno a funzionare.
    </>
  ),

  languages: "Lingue",
  languagesHelp:
    "Ognuno sceglie la propria tra quelle che Lei seleziona. Determina testi, date e numeri.",
  openLanguages: "Lingue disponibili",
  reference: "Riferimento",
  referenceLanguage: "Lingua di riferimento",
  referenceHelp: "Usata quando un nome creato da Lei non è tradotto.",

  administration: "Amministrazione",
  administrationIntro: "Le impostazioni comuni a tutte le società.",
  administrationRefused: "Questa pagina è riservata all'amministratore del CRM.",
  siteAddress: "Indirizzo del sito",
  myTenants: "Le mie società",
  host: "Host",
  hostHelp: (host) =>
    `Comune a tutte le società. Ognuna ha il proprio indirizzo davanti: norelia.${host}, atelier-brun.${host}.`,
  noHostHelp: (general) =>
    `Comune a tutte le società. Senza host, il loro indirizzo è ${general}/norelia.`,
  hostActive: "Attivo: questo host è in uso.",
  hostChecking: (host) => `Verifica degli indirizzi in .${host}…`,
  hostWaiting: "In attesa.",
  hostObstacles: {
    unreachable: (host) =>
      `Nessuno risponde ancora agli indirizzi in .${host}. Restano da configurare il DNS o il certificato.`,
    elsewhere: (host) =>
      `Un altro sito risponde agli indirizzi in .${host}. Devono portare a questo CRM.`,
    insecure: () => "L'indirizzo del CRM (CRM_PUBLIC_URL) deve usare https.",
    no_public_address: () => "L'indirizzo del CRM (CRM_PUBLIC_URL) non è impostato.",
  },
  hostWaitingHelp:
    "Le società mantengono il loro indirizzo attuale. Il CRM verifica ogni minuto e userà questo host appena sarà pronto.",
  reservedNames: "Nomi già usati da altri siti",
  reservedNamesHelp: "Nessuna società potrà usarli.",
  newReservedName: "Nome da aggiungere",
  reservedNameExample: "Esempio: doc",

  countries: "Paesi",
  countriesHelp: "Comune a tutte le società. Gli indirizzi scelgono il paese da questo elenco.",
  searchCountries: "Paese, codice, cultura, lingua o LCID",
  countryCount: (count) => plural(count, "paese", "paesi"),
  noCountry: "Nessun paese corrisponde.",
  cultures: "Culture",
  cultureCount: (count) => plural(count, "cultura", "culture"),
  noCulture: "Nessuna",
  cultureTag: "Cultura",
  cultureLanguage: "Lingua",
  holidays: "Giorni festivi",
  showHolidays: "Vedi i festivi",
  unknownHolidays: "Non noti",
  holidaysOf: (country) => `Giorni festivi: ${country}`,
  previousYear: "Anno precedente",
  nextYear: "Anno successivo",
  holidayDate: "Data",
  holiday: "Festa",
  dayOff: "Giorno non lavorativo",
  onlyRegions: (regions) => `Solo: ${regions}`,
  unpublishedHolidays: (names) => `Date ufficiali non ancora pubblicate: ${names}.`,

  failedReactions: "Reazioni non riuscite",
  failedReactionsHelp:
    "Il CRM non è riuscito a reagire a questi eventi, nonostante vari tentativi. Quelli della stessa scheda attendono dietro.",
  tryAgain: "Riprova",
  waitingBehind: (count) =>
    plural(count, "evento attende dietro", "eventi attendono dietro"),
};
export default core;
