/** The names proposed in other languages, for the whole CRM. */
import type { Texts } from "../index.ts";

const translation: Texts["translation"] = {
  title: "Übersetzung",
  intro: "Wenn jemand ein Modul, ein Objekt, ein Feld oder eine Seite anlegt, schlägt das CRM den Namen auf Englisch und in den anderen Sprachen des Unternehmens vor. DeepL übersetzt ihn.",
  sent: "Nur diese Namen gehen an DeepL, nie der Inhalt der Datensätze.",
  off: "Kein Schlüssel: Diese Namen werden von Hand eingegeben.",
  on: "Die Übersetzung ist aktiv.",
  since: (when) => `Schlüssel hinterlegt: ${when}`,
  used: (used, limit) => `${used} von ${limit} Zeichen in diesem Zeitraum verbraucht.`,
  full: "Das DeepL-Kontingent ist aufgebraucht: Bis zum nächsten Zeitraum werden Namen von Hand eingegeben.",
  failing: "Die Übersetzung funktioniert gerade nicht.",
  key: "DeepL-Schlüssel",
  newKey: "Neuer DeepL-Schlüssel",
  keyHelp: "In Ihrem DeepL-Konto auf der Seite der API-Schlüssel. Das CRM prüft und verschlüsselt ihn und zeigt ihn nie wieder an.",
  save: "Schlüssel speichern",
  saved: "Schlüssel gespeichert.",
  remove: "Schlüssel entfernen",
  removeTitle: "DeepL-Schlüssel entfernen?",
  removeHelp: "Diese Namen werden dann in allen Unternehmen von Hand eingegeben.",
};
export default translation;
