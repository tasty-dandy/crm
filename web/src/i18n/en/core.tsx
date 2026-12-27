import type { Texts } from "../index.ts";

const core: Texts["core"] = {
  tagline: "Your client accounts, all in one place.",
  signInIntro: "Sign in to get back to your client accounts.",
  signIn: "Sign in",
  signInAction: "Sign in",
  signOut: "Sign out",
  signInOtherwise: "Sign in another way",
  welcome: "Welcome",
  email: "Email",
  password: "Password",
  wrongPassword: "Wrong email or password. After 10 attempts, sign-in is blocked for 15 minutes.",
  lostPassword: "Forgotten password? Contact CRM support.",
  otherServices: "Do you use Google, Microsoft or another service? Open the address of your company.",
  unknownAddress: "Unknown address",
  unknownAddressIntro: "No company uses this address.",
  unknownAddressHelp: "Check the address you were given, or sign in with your email.",
  or: "or",
  continueWith: (provider) => `Continue with ${provider}`,
  joinWith: (provider) => `Join with ${provider}`,
  oneMoment: "Just a moment.",
  backToSignIn: "Back to sign-in",

  install: "Install the CRM",
  installIntro: "Create your account. You will be the administrator.",
  yourName: "Your name",
  choosePassword: "Choose a password",
  passwordHelp: "At least 12 characters.",
  createAccount: "Create my account",
  goToSignIn: "Go to sign-in",

  invitation: "Invitation",
  invitationIntro: "Join your team in the CRM.",
  askNewLink: "Ask the person who invited you for a new link.",
  join: (tenant) => `Join ${tenant}`,
  joinAction: (tenant) => `Join ${tenant}`,
  invitedAs: (role) => `You are invited with the role “${role}”.`,
  invitationSentTo: "Invitation sent to",
  yourNameHelp: "It will appear next to your changes.",
  yourPassword: "Your password",
  yourPasswordHelp: "The one you already use in the CRM.",
  yourPasswordWrong: "Wrong password.",

  chooseTenant: "Choose a company",
  hello: (name) => `Hello ${name}`,
  severalTenants: "Your sign-in opens several companies.",
  oneTenant: "Your sign-in opens one company.",
  firstTenant: "Create your first company to get started.",
  noTenant: "Your sign-in no longer opens any company. Ask for an invitation.",
  where: "Where do you want to work?",
  createTenant: "Create a company",
  administerCrm: "Administer the CRM",
  tenantName: "Company name",
  tenantNameHelp: "Its address in the CRM will be based on it. You will be its administrator.",
  createThisTenant: "Create the company",

  mainMenu: "Main menu",
  changeTenant: (tenant) => `${tenant}, change company`,
  settings: "Settings",
  language: "Language",
  noAccess: "No access",
  noAccessIntro: "Your sign-in does not open this company.",
  noAccessHelp: "Ask its administrator for an invitation, or sign in another way.",
  seeMyTenants: "See my companies",
  unknownPage: "Page not found",
  unknownPageTitle: "This page does not exist",
  backHome: "Back to the home page",

  tenantSettings: "Company settings",
  settingsLocked: (tenant) => `Only the administrators of ${tenant} can change these settings.`,
  settingsSaved: "Settings saved.",
  nameHelp: "Changing it does not change the address.",
  address: "Address in the CRM",
  addressHelp: "Lowercase letters without accents, digits and hyphens.",
  moving: (former) => (
    <>
      The former address, {former}, will lead to the new one. Your colleagues' links and bookmarks
      will keep working.
    </>
  ),

  languages: "Languages",
  languagesHelp:
    "Everyone chooses their own among those you tick. It sets the texts, dates and numbers.",
  openLanguages: "Available languages",
  reference: "Reference",
  referenceLanguage: "Reference language",
  referenceHelp: "Used when a name you created has no translation.",

  administration: "Administration",
  administrationIntro: "The settings shared by all companies.",
  administrationRefused: "Only the administrator of the CRM can open this page.",
  siteAddress: "Site address",
  myTenants: "My companies",
  host: "Host",
  hostHelp: (host) =>
    `Shared by all companies. Each one has its address in front: norelia.${host}, atelier-brun.${host}.`,
  noHostHelp: (general) =>
    `Shared by all companies. Without a host, their address is ${general}/norelia.`,
  reservedNames: "Names already used by other sites",
  reservedNamesHelp: "Separated by commas. No company will be able to take them.",
};
export default core;
