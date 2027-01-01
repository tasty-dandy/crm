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
};

export default access;
