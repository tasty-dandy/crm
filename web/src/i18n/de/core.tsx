import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const core: Texts["core"] = {
  tagline: "Ihre Kunden, alles an einem Ort.",
  signInIntro: "Melden Sie sich an, um zu Ihren Kunden zu gelangen.",
  signIn: "Anmeldung",
  signInAction: "Anmelden",
  signOut: "Abmelden",
  signInOtherwise: "Anders anmelden",
  welcome: "Willkommen",
  email: "E-Mail",
  password: "Passwort",
  wrongPassword:
    "E-Mail oder Passwort falsch. Nach 10 Versuchen ist die Anmeldung 15 Minuten gesperrt.",
  lostPassword: "Passwort vergessen? Wenden Sie sich an den CRM-Support.",
  otherServices:
    "Sie nutzen Google, Microsoft oder einen anderen Dienst? Geben Sie Ihre E-Mail ein oder öffnen Sie die Adresse Ihres Unternehmens.",
  unknownAddress: "Unbekannte Adresse",
  unknownAddressIntro: "Kein Unternehmen verwendet diese Adresse.",
  unknownAddressHelp:
    "Prüfen Sie die Adresse, die Sie erhalten haben, oder melden Sie sich mit Ihrer E-Mail an.",
  or: "oder",
  continueWith: (provider) => `Weiter mit ${provider}`,
  joinWith: (provider) => `Beitreten mit ${provider}`,
  oneMoment: "Einen Augenblick bitte.",
  backToSignIn: "Zurück zur Anmeldung",

  install: "CRM einrichten",
  installIntro: "Legen Sie Ihren Zugang an. Sie werden der Administrator.",
  yourName: "Ihr Name",
  choosePassword: "Wählen Sie ein Passwort",
  passwordHelp: "Mindestens 12 Zeichen.",
  createAccount: "Zugang anlegen",
  goToSignIn: "Zur Anmeldung",

  newHere: "Noch kein Zugang?",
  signUpLink: "Registrieren",
  signUp: "Zugang anlegen",
  signUpIntro: "Danach legen Sie Ihr Kundenkonto an.",
  signUpAction: "Meinen Zugang anlegen",
  alreadySignedUp: "Ich habe bereits einen Zugang",
  helloNewCustomer: (name) => `Hallo ${name}, legen Sie Ihr Kundenkonto an`,
  newCustomerIntro: "Es fasst Ihre Unternehmen zusammen.",
  customerName: "Name des Kundenkontos",
  createCustomer: "Kundenkonto anlegen",
  expectingTenant:
    "Sollten Sie einem Unternehmen beitreten? Bitten Sie dessen Administrator um eine Einladung.",
  inPreparation: "In Vorbereitung",
  customerCreated:
    "Ihr Kundenkonto ist angelegt. Ein Administrator des CRM muss ihm nun einen Server und Speicherplatz zuweisen.",
  comeBackLater:
    "Kommen Sie danach hierher zurück: Sie können dann Ihr erstes Unternehmen anlegen.",
  signUps: "Registrierungen",
  validateEmails: "E-Mail-Adressen bestätigen lassen",
  validateEmailsLocked:
    "Noch nicht verfügbar: Das CRM versendet keine E-Mails. Bis dahin erhält jeder, der sich registriert, Zugang, ohne dass seine Adresse geprüft wird.",

  invitation: "Einladung",
  invitationIntro: "Kommen Sie zu Ihrem Team im CRM.",
  askNewLink: "Bitten Sie die Person, die Sie eingeladen hat, um einen neuen Link.",
  join: (tenant) => `${tenant} beitreten`,
  joinAction: (tenant) => `${tenant} beitreten`,
  invitedAs: (profile) => `Sie sind mit dem Profil „${profile}“ eingeladen.`,
  invitationSentTo: "Einladung gesendet an",
  yourNameHelp: "Er erscheint neben Ihren Änderungen.",
  yourPassword: "Ihr Passwort",
  yourPasswordHelp: "Das Passwort, das Sie im CRM bereits verwenden.",
  yourPasswordWrong: "Falsches Passwort.",

  chooseTenant: "Unternehmen wählen",
  hello: (name) => `Hallo ${name}`,
  severalTenants: "Ihre Anmeldung öffnet mehrere Unternehmen.",
  oneTenant: "Ihre Anmeldung öffnet ein Unternehmen.",
  noTenant: "Ihre Anmeldung öffnet kein Unternehmen mehr. Bitten Sie um eine Einladung.",
  where: "Wo möchten Sie arbeiten?",
  createTenant: "Unternehmen anlegen",
  administerCrm: "CRM verwalten",
  tenantName: "Name des Unternehmens",
  tenantNameHelp: "Danach stellen Sie seine Sprachen, Eigenschaften und Adressen ein.",
  createThisTenant: "Unternehmen jetzt anlegen",
  beingCreated: "Wird angelegt…",
  creationGoesOn: (tenant) =>
    `Sobald ${tenant} bereit ist, gelangen Sie dorthin. Sie können diese Seite auch schließen: Das Anlegen läuft weiter.`,
  creationFailed: "Das Anlegen ist nicht gelungen.",
  serverSilent: "Der Server hat nicht geantwortet.",
  creationFailedHelp:
    "Sie müssen nichts neu eingeben: Der Name bleibt erhalten. Falls es wieder vorkommt, informieren Sie den Administrator des CRM.",
  giveUp: "Verwerfen",

  mainMenu: "Hauptmenü",
  hideMenu: "Menü ausblenden",
  showMenu: "Menü einblenden",
  changeTenant: (tenant) => `${tenant}, Unternehmen wechseln`,
  settings: "Einstellungen",
  language: "Sprache",
  outOfReach: "Derzeit nicht verfügbar",
  noAccess: "Kein Zugriff",
  noAccessIntro: "Ihre Anmeldung öffnet dieses Unternehmen nicht.",
  noAccessHelp: "Bitten Sie den Administrator um eine Einladung oder melden Sie sich anders an.",
  copyGone: "Kopie gelöscht",
  copyGoneIntro: (name) => `Die Kopie „${name}“ gibt es nicht mehr.`,
  copyGoneHelp: "Ein Administrator des Unternehmens hat sie gelöscht. Ihre Arbeit in den anderen Unternehmen ist nicht betroffen.",
  seeMyTenants: "Meine Unternehmen ansehen",
  crashed: "Auf dieser Seite ist ein Problem aufgetreten",
  crashedHelp: "Es liegt nicht an Ihnen. Laden Sie die Seite neu, oder gehen Sie woandershin. Was nicht gespeichert war, ist verloren.",
  reload: "Seite neu laden",
  crashDetails: "Technische Details, um das Problem zu melden",
  unknownPage: "Seite nicht gefunden",
  unknownPageTitle: "Diese Seite gibt es nicht",
  backHome: "Zurück zur Startseite",

  tenantTab: "Unternehmen",
  settingsLocked: (tenant) =>
    `Nur die Administratoren von ${tenant} können diese Einstellungen ändern.`,
  settingsSaved: "Einstellungen gespeichert.",
  nameHelp: "Eine Änderung ändert die Adresse nicht.",
  address: "Adresse im CRM",
  addressHelp: "Kleinbuchstaben ohne Umlaute, Ziffern und Bindestriche.",
  referenceCountry: "Referenzland",
  referenceCountryHelp: "Wird für jede neue Firma und jede neue Adresse vorgeschlagen.",
  ownAddress: "Webadresse",
  noOwnAddress: "Es ist noch kein Host eingestellt. Er wird unter „CRM verwalten“ gewählt.",
  ownAddressWaiting: "Noch nicht verwendet: Bis dahin gilt weiterhin die Adresse oben.",
  testAddress: "Testen",
  addressLeadsHere: "Diese Adresse führt zu diesem CRM.",
  addressObstacles: {
    checking: "Noch nicht geprüft.",
    unreachable: "Unter dieser Adresse antwortet nichts. DNS oder Zertifikat müssen noch eingerichtet werden.",
    elsewhere: "Unter dieser Adresse antwortet eine andere Website. Sie muss zu diesem CRM führen.",
    insecure: "Die Adresse des CRM (CRM_PUBLIC_URL) muss https verwenden.",
    no_public_address: "Die Adresse des CRM (CRM_PUBLIC_URL) ist nicht eingestellt.",
  },
  moving: (former) => (
    <>
      Die bisherige Adresse, {former}, führt künftig zur neuen. Die Links und Lesezeichen Ihrer
      Kollegen funktionieren weiter.
    </>
  ),

  languages: "Sprachen",
  languagesHelp:
    "Jede Person wählt ihre eigene unter denen, die Sie ankreuzen. Sie bestimmt Texte, Datumsangaben und Zahlen.",
  openLanguages: "Verfügbare Sprachen",
  reference: "Referenz",
  referenceLanguage: "Referenzsprache",
  referenceHelp: "Wird verwendet, wenn ein von Ihnen angelegter Name nicht übersetzt ist.",

  administration: "Verwaltung",
  administrationIntro: "Die gemeinsamen Einstellungen aller Unternehmen.",
  administrationRefused: "Diese Seite ist dem Administrator des CRM vorbehalten.",
  siteAddress: "Adresse der Website",
  myTenants: "Meine Unternehmen",
  host: "Host",
  hostHelp: (host) =>
    `Für alle Unternehmen gleich. Davor steht die Adresse jedes Unternehmens: norelia.${host}, atelier-brun.${host}.`,
  noHostHelp: (general) =>
    `Für alle Unternehmen gleich. Ohne Host lautet ihre Adresse ${general}/norelia.`,
  hostActive: "Aktiv: Dieser Host wird verwendet.",
  hostChecking: (host) => `Adressen mit .${host} werden geprüft…`,
  hostWaiting: "Wartet.",
  hostObstacles: {
    unreachable: (host) =>
      `Unter den Adressen mit .${host} antwortet noch nichts. DNS oder Zertifikat müssen noch eingerichtet werden.`,
    elsewhere: (host) =>
      `Unter den Adressen mit .${host} antwortet eine andere Website. Sie müssen zu diesem CRM führen.`,
    insecure: () => "Die Adresse des CRM (CRM_PUBLIC_URL) muss https verwenden.",
    no_public_address: () => "Die Adresse des CRM (CRM_PUBLIC_URL) ist nicht eingestellt.",
  },
  hostWaitingHelp:
    "Die Unternehmen behalten ihre aktuelle Adresse. Das CRM prüft jede Minute und verwendet diesen Host, sobald er bereit ist.",
  reservedNames: "Bereits von anderen Websites verwendete Namen",
  reservedNamesHelp: "Kein Unternehmen kann sie verwenden.",
  newReservedName: "Hinzuzufügender Name",
  reservedNameExample: "Beispiel: doc",

  countries: "Länder",
  countriesHelp: "Für alle Unternehmen gleich. Firmen und Adressen wählen ihr Land aus dieser Liste.",
  searchCountries: "Land, Währung, Kultur, Sprache oder Code",
  countryCount: (count) => plural(count, "Land", "Länder"),
  noCountry: "Kein passendes Land.",
  currencies: "Währungen",
  noCurrency: "Keine",
  cultures: "Kulturen",
  cultureCount: (count) => plural(count, "Kultur", "Kulturen"),
  noCulture: "Keine",
  cultureTag: "Kultur",
  cultureLanguage: "Sprache",
  holidays: "Feiertage",
  showHolidays: "Feiertage anzeigen",
  unknownHolidays: "Nicht bekannt",
  holidaysOf: (country) => `Feiertage: ${country}`,
  previousYear: "Vorheriges Jahr",
  nextYear: "Nächstes Jahr",
  previousMonth: "Vorheriger Monat",
  nextMonth: "Nächster Monat",
  daysOff: (count) => plural(count, "Feiertag", "Feiertage"),
  kindCount: (kind, count) => `${kind}: ${count}`,
  regionalHolidays: (count) => `+ ${plural(count, "weiterer in einigen Regionen", "weitere in einigen Regionen")}`,
  holidayKinds: { mandatory: "Verpflichtend", optional: "Optional", worked: "Arbeitstag" },
  holidayKindHelp: {
    mandatory: "Arbeitsfrei für alle.",
    optional: "Der Arbeitgeber muss ihn nicht gewähren.",
    worked: "Fest ohne freien Tag.",
  },
  ordinaryDay: "Gewöhnlicher Tag",
  noHoliday: "Kein Fest an diesem Tag.",
  onlyRegions: (regions, count) =>
    `Nur in ${count === 1 ? "der Region" : "den Regionen"} ${regions}.`,
  kindInRegions: (kind, regions, count) =>
    `${kind} in ${count === 1 ? "der Region" : "den Regionen"} ${regions}.`,
  insteadOf: (date) => `Für das Fest am ${date}.`,
  offInstead: (date) => `Stattdessen arbeitsfrei am ${date}.`,
  offInRegions: (date, regions, count) =>
    `Arbeitsfrei am ${date} in ${count === 1 ? "der Region" : "den Regionen"} ${regions}.`,
  unpublishedHolidays: (names) => `Amtliche Termine noch nicht veröffentlicht: ${names}.`,

  failedReactions: "Fehlgeschlagene Reaktionen",
  failedReactionsHelp:
    "Das CRM konnte trotz mehrerer Versuche nicht auf diese Ereignisse reagieren. Weitere Ereignisse desselben Datensatzes warten dahinter.",
  tryAgain: "Erneut versuchen",
  waitingBehind: (count) =>
    plural(count, "Ereignis wartet dahinter", "Ereignisse warten dahinter"),
};
export default core;
