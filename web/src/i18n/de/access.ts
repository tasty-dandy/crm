/** What a person lets applications and agents do for them. */
import type { Texts } from "../index.ts";

const access: Texts["access"] = {
  title: "API-Zugriff",
  intro: (tenant) =>
    `Was eine Anwendung oder ein Agent bei ${tenant} für Sie tun darf. Ein Zugriffsprofil geht nie über Ihre eigenen Rechte hinaus.`,
  mine: "Meine Zugriffsprofile",
  create: "Neues Zugriffsprofil",
  empty: "Kein Zugriffsprofil",
  emptyHelp: "Ein Zugriffsprofil legt fest, was eine Anwendung oder ein Agent für Sie tun darf. Es geht nie über Ihre eigenen Rechte hinaus. Erstellen Sie eines oder mehrere, und verwenden Sie sie wieder.",
  example: "Beispiel: Nur Lesen",
  choose: "Sie sehen nur Ihre eigenen Rechte. Entfernen Sie die Häkchen bei denen, die die Anwendung nicht haben soll.",
  missing: "„–“: Sie haben dieses Recht nicht und können es nicht vergeben.",
  notYours: "Sie haben dieses Recht nicht",
  noRight: "Ihre Rolle gibt Ihnen noch kein Recht, das Sie in ein Zugriffsprofil aufnehmen können.",
  lost: (count, rights) =>
    count === 1
      ? `Sie haben dieses Recht nicht mehr: ${rights}. Es ist wirkungslos und gilt wieder, sobald Sie es zurückerhalten.`
      : `Sie haben diese Rechte nicht mehr: ${rights}. Sie sind wirkungslos und gelten wieder, sobald Sie sie zurückerhalten.`,
  gained: (count, rights) =>
    count === 1
      ? `Sie haben seitdem ein neues Recht erhalten: ${rights}. Es ist nicht angekreuzt.`
      : `Sie haben seitdem neue Rechte erhalten: ${rights}. Sie sind nicht angekreuzt.`,
  submit: "Zugriffsprofil erstellen",
  askDeletion: "Zugriffsprofil löschen…",
  delete: "Zugriffsprofil löschen",
  unused: "Keine Verbindung verwendet es.",
  toOpen: "Um Zugriffsprofile zu erstellen",
  connections: "Meine Verbindungen",
  newKey: "Neuer API-Schlüssel",
  noConnection: "Keine Verbindung",
  noConnectionHelp: "Mit einem API-Schlüssel arbeitet eine Anwendung für Sie, mit einem Ihrer Zugriffsprofile. Ein Agent wie Claude verbindet sich ohne Schlüssel.",
  /** Before the link to the contract of the API. */
  forDevelopers: "Eine Anwendung, die Sie oder ein Dienstleister schreiben?",
  documentation: "API-Dokumentation",
  kinds: { key: "API-Schlüssel", agent: "Agent" },
  kind: "Typ",
  profile: "Zugriffsprofil",
  end: "Ende",
  endless: "Ohne Ende",
  lastCall: "Letzter Aufruf",
  never: "nie",
  state: "Status",
  states: { active: "Aktiv", suspended: "Ausgesetzt", ended: "Abgelaufen", cut: "Getrennt" },
  suspended: "Mit Ihrer Rolle können Sie keinen API-Schlüssel mehr erstellen. Ihre Schlüssel sind ausgesetzt und funktionieren wieder, sobald Sie dieses Recht zurückerhalten.",
  usedBy: (names) =>
    `Verwendet von: ${names}.`,
  notUsed: "Verwendet von: keiner Verbindung.",
  inUse: (count, names) =>
    count === 1
      ? `Eine Verbindung verwendet dieses Profil: ${names}. Die Änderung gilt ab dem nächsten Aufruf.`
      : `${count} Verbindungen verwenden dieses Profil: ${names}. Die Änderung gilt ab dem nächsten Aufruf.`,
  successor: (count) =>
    count === 1 ? "Eine Verbindung verwendet es. Welches Profil ersetzt es?" : `${count} Verbindungen verwenden es. Welches Profil ersetzt es?`,
  profileFirst: "Beginnen Sie mit einem Zugriffsprofil",
  profileFirstHelp: "Es legt fest, was der Schlüssel darf. Danach kehren Sie zum Schlüssel zurück.",
  keyExample: "Beispiel: Website",
  keyName: "Der Name der Anwendung, die ihn verwendet. Er erscheint im Verlauf der Einträge.",
  ends: { days: "In 90 Tagen", year: "In 1 Jahr", date: "An einem Datum", never: "Ohne Ende" },
  lastDay: "Letzter Tag",
  until: (day) =>
    `Er funktioniert bis einschließlich ${day}.`,
  endlessHelp: "Er funktioniert, bis Sie ihn trennen.",
  createKey: "Schlüssel erstellen",
  ready: "Ihr Schlüssel ist bereit",
  copyNow: "Kopieren Sie ihn jetzt: Er wird nie wieder angezeigt.",
  key: "API-Schlüssel",
  copiedKey: "Ich habe den Schlüssel kopiert",
  leavingKey: "Dieser Schlüssel wird nie wieder angezeigt. Wenn Sie ihn nicht kopiert haben, müssen Sie einen neuen erstellen.",
  stay: "Bleiben",
  askCut: "Trennen…",
  cutOne: (name) =>
    `„${name}“ trennen`,
  cutTitle: (name) =>
    `„${name}“ trennen?`,
  cutHelp: "Ihre Aufrufe werden sofort abgelehnt. Eine getrennte Verbindung lässt sich nicht wiederherstellen: Sie müssen einen neuen Schlüssel erstellen.",
  cut: "Verbindung trennen",
};

export default access;
