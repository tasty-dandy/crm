import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const core: Texts["core"] = {
  tagline: "Sus cuentas de clientes, en un solo lugar.",
  signInIntro: "Inicie sesión para volver a sus cuentas de clientes.",
  signIn: "Inicio de sesión",
  signInAction: "Iniciar sesión",
  signOut: "Cerrar sesión",
  signInOtherwise: "Iniciar sesión de otra forma",
  welcome: "Le damos la bienvenida",
  email: "Correo electrónico",
  password: "Contraseña",
  wrongPassword:
    "Correo o contraseña incorrectos. Tras 10 intentos, el acceso se bloquea 15 minutos.",
  lostPassword: "¿Ha olvidado su contraseña? Contacte con el soporte del CRM.",
  otherServices: "¿Usa Google, Microsoft u otro servicio? Abra la dirección de su empresa.",
  unknownAddress: "Dirección desconocida",
  unknownAddressIntro: "Ninguna empresa usa esta dirección.",
  unknownAddressHelp: "Compruebe la dirección que le han dado o inicie sesión con su correo.",
  or: "o",
  continueWith: (provider) => `Continuar con ${provider}`,
  joinWith: (provider) => `Unirse con ${provider}`,
  oneMoment: "Un momento, por favor.",
  backToSignIn: "Volver al inicio de sesión",

  install: "Instalar el CRM",
  installIntro: "Cree su acceso. Usted será el administrador.",
  yourName: "Su nombre",
  choosePassword: "Elija una contraseña",
  passwordHelp: "12 caracteres como mínimo.",
  createAccount: "Crear mi acceso",
  goToSignIn: "Ir al inicio de sesión",

  invitation: "Invitación",
  invitationIntro: "Únase a su equipo en el CRM.",
  askNewLink: "Pida un nuevo enlace a la persona que le invitó.",
  join: (tenant) => `Únase a ${tenant}`,
  joinAction: (tenant) => `Unirme a ${tenant}`,
  invitedAs: (role) => `Tiene una invitación con el rol «${role}».`,
  invitationSentTo: "Invitación enviada a",
  yourNameHelp: "Aparecerá junto a sus cambios.",
  yourPassword: "Su contraseña",
  yourPasswordHelp: "La que ya usa en el CRM.",
  yourPasswordWrong: "Contraseña incorrecta.",

  chooseTenant: "Elegir una empresa",
  hello: (name) => `Hola, ${name}`,
  severalTenants: "Su acceso abre varias empresas.",
  oneTenant: "Su acceso abre una empresa.",
  firstTenant: "Cree su primera empresa para empezar.",
  noTenant: "Su acceso ya no abre ninguna empresa. Pida una invitación.",
  where: "¿Dónde quiere trabajar?",
  createTenant: "Crear una empresa",
  administerCrm: "Administrar el CRM",
  tenantName: "Nombre de la empresa",
  tenantNameHelp: "De él saldrá su dirección en el CRM. Usted será su administrador.",
  createThisTenant: "Crear la empresa",
  beingCreated: "Creación en curso…",
  creationGoesOn: (tenant) =>
    `Entrará en ${tenant} en cuanto esté lista. También puede cerrar esta página: la creación continúa.`,
  creationFailed: "La creación no se ha completado.",
  serverSilent: "El servidor no ha respondido.",
  creationFailedHelp:
    "No hay que volver a escribir nada: el nombre se conserva. Si se repite, avise al administrador del CRM.",
  giveUp: "Abandonar",

  mainMenu: "Menú principal",
  changeTenant: (tenant) => `${tenant}, cambiar de empresa`,
  settings: "Ajustes",
  language: "Idioma",
  outOfReach: "No disponible por ahora",
  noAccess: "Sin acceso",
  noAccessIntro: "Su acceso no abre esta empresa.",
  noAccessHelp: "Pida una invitación a su administrador o inicie sesión de otra forma.",
  seeMyTenants: "Ver mis empresas",
  unknownPage: "Página no encontrada",
  unknownPageTitle: "Esta página no existe",
  backHome: "Volver al inicio",

  tenantSettings: "Ajustes de la empresa",
  settingsLocked: (tenant) => `Solo los administradores de ${tenant} pueden cambiar estos ajustes.`,
  settingsSaved: "Ajustes guardados.",
  nameHelp: "Cambiarlo no modifica la dirección.",
  address: "Dirección en el CRM",
  addressHelp: "Minúsculas sin acentos, cifras y guiones.",
  moving: (former) => (
    <>
      La dirección anterior, {former}, llevará a la nueva. Los enlaces y favoritos de sus compañeros
      seguirán funcionando.
    </>
  ),

  languages: "Idiomas",
  languagesHelp:
    "Cada persona elige el suyo entre los que usted marque. Define los textos, las fechas y los números.",
  openLanguages: "Idiomas disponibles",
  reference: "Referencia",
  referenceLanguage: "Idioma de referencia",
  referenceHelp: "Se usa cuando un nombre que usted ha creado no está traducido.",

  administration: "Administración",
  administrationIntro: "Los ajustes comunes a todas las empresas.",
  administrationRefused: "Esta página está reservada al administrador del CRM.",
  siteAddress: "Dirección del sitio",
  myTenants: "Mis empresas",
  host: "Host",
  hostHelp: (host) =>
    `Común a todas las empresas. Cada una tiene su dirección delante: norelia.${host}, atelier-brun.${host}.`,
  noHostHelp: (general) =>
    `Común a todas las empresas. Sin host, su dirección es ${general}/norelia.`,
  hostActive: "Activo: este host está en uso.",
  hostChecking: (host) => `Comprobando las direcciones en .${host}…`,
  hostWaiting: "En espera.",
  hostObstacles: {
    unreachable: (host) =>
      `Nada responde todavía en las direcciones en .${host}. Falta configurar su DNS o su certificado.`,
    elsewhere: (host) =>
      `Otro sitio responde en las direcciones en .${host}. Deben llevar a este CRM.`,
    insecure: () => "La dirección del CRM (CRM_PUBLIC_URL) debe usar https.",
    no_public_address: () => "La dirección del CRM (CRM_PUBLIC_URL) no está configurada.",
  },
  hostWaitingHelp:
    "Las empresas conservan su dirección actual. El CRM lo comprueba cada minuto y usará este host en cuanto esté listo.",
  reservedNames: "Nombres ya usados por otros sitios",
  reservedNamesHelp: "Ninguna empresa podrá usarlos.",
  newReservedName: "Nombre que añadir",
  reservedNameExample: "Ejemplo: doc",

  countries: "Países",
  countriesHelp: "Común a todas las empresas. Las direcciones eligen su país en esta lista.",
  searchCountries: "País, código, cultura, idioma o LCID",
  countryCount: (count) => plural(count, "país", "países"),
  noCountry: "Ningún país coincide.",
  cultures: "Culturas",
  cultureCount: (count) => plural(count, "cultura", "culturas"),
  noCulture: "Ninguna",
  cultureTag: "Cultura",
  cultureLanguage: "Idioma",
  holidays: "Días festivos",
  showHolidays: "Ver festivos",
  unknownHolidays: "No conocidos",
  holidaysOf: (country) => `Días festivos: ${country}`,
  previousYear: "Año anterior",
  nextYear: "Año siguiente",
  holidayDate: "Fecha",
  holiday: "Fiesta",
  dayOff: "Día no laborable",
  onlyRegions: (regions) => `Solo: ${regions}`,
  unpublishedHolidays: (names) => `Fechas oficiales aún sin publicar: ${names}.`,

  failedReactions: "Reacciones fallidas",
  failedReactionsHelp:
    "El CRM no ha podido reaccionar a estos eventos, pese a varios intentos. Los de la misma ficha esperan detrás.",
  tryAgain: "Reintentar",
  waitingBehind: (count) =>
    plural(count, "evento espera detrás", "eventos esperan detrás"),
};
export default core;
