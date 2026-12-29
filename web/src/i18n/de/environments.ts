import type { Texts } from "../index.ts";

const environments: Texts["environments"] = {
  title: "Umgebungen",
  production: "Produktion",
  productionHelp: (connection) => `Hier arbeitet Ihr Team. Verbindung: ${connection}.`,
  noVersion: "Ohne Version",
  version: (number: number, name: string) => `v${number} · ${name}`,
  firstVersion: "Erste Einstellungen",
  waiting: "Wartet auf Übertragung ins Git-Repository",
  why: "Jede Version Ihrer Einstellungen aufbewahren",
  whyHelp: "Verbinden Sie ein Git-Repository: Das CRM bewahrt dort die Versionen Ihrer Einstellungen auf. Es ist nötig, um Einstellungen getrennt auszuprobieren, ohne die Produktion zu berühren.",
  neverRecords: "Ihre Firmen und Kontakte gelangen nie dorthin.",
  link: "Git-Repository verbinden",
  editing: "Git-Repository ändern",
  formHelp: "Legen Sie bei GitHub, GitLab oder einem anderen Dienst ein leeres privates Repository an, dann einen Zugriffsschlüssel mit Schreibrecht.",
  url: "Adresse des Repositorys",
  urlExample: "Beispiel: https://github.com/norelia/crm-einstellungen",
  key: "Zugriffsschlüssel",
  keyHelp: "Er wird nie wieder angezeigt.",
  keyKept: "Leer lassen, um den gespeicherten zu behalten.",
  username: "Benutzername",
  usernameHelp: "Nur wenn Ihr Dienst einen zum Schlüssel verlangt.",
  checkAndLink: "Prüfen und verbinden",
  checkAndSave: "Prüfen und speichern",
  repository: "Git-Repository",
  checkedOn: (when) => `Geprüft: ${when}.`,
  check: "Prüfen",
  broken: "Das Git-Repository antwortet nicht mehr wie erwartet",
  workGoesOn: "Ihr Team kann weiterarbeiten.",
};

export default environments;
