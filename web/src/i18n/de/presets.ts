/** Values to start with, that the profiles give to people. */
import type { Texts } from "../index.ts";
import { list } from "../../ui/format.ts";
import { number, plural } from "../words.ts";

const presets: Texts["presets"] = {
  title: "Presets",
  one: "Preset",
  intro: "Ein Preset füllt Felder vorab aus, wenn etwas angelegt wird. Ein Profil legt dann fest, wer es verwenden kann.",
  create: "Neues Preset",
  name: "Name des Presets",
  example: "Beispiel: Frankreich",
  none: "Kein Preset",
  toEdit: "Um die Presets zu ändern",
  object: "Gilt für",
  objectFixed: "Ändert sich nicht mehr, sobald das Preset erstellt ist.",
  objectHelp: "Die auszufüllenden Felder wählen Sie danach.",
  fields: "Vorausgefüllte Felder",
  fieldsHelp: "Fügen Sie ein Feld hinzu und legen Sie fest, wie es ausgefüllt wird.",
  noFields: "Noch kein Feld.",
  addField: "Feld hinzufügen",
  /** How a field is filled. */
  mode: "Ausfüllen mit",
  modes: { constant: "Konstante", copy: "Kopie aus einer Quelle" },
  source: "Quelle",
  value: "Wert",
  profiles: (count) => (count ? plural(count, "Profil", "Profile") : "Kein Profil"),
  deletion: (count) =>
    count === 0
      ? "Kein Profil verwendet es."
      : count === 1
        ? "Ein Profil verwendet es und bietet es dann nicht mehr an."
        : `${number(count)} Profile verwenden es und bieten es dann nicht mehr an.`,
  imports: (count) => plural(count, "Import", "Importe"),
  /** The imports that have it. */
  deletionFor: (imports) =>
    imports.length === 1
      ? `Ein Import verwendet es und wartet dann auf eine andere Wahl: ${imports[0]}.`
      : `${number(imports.length)} Importe verwenden es und warten dann auf eine andere Wahl: ${list(imports)}.`,
  /** In a profile. */
  ofProfile: "Wählen Sie die Presets aus, die diese Personen beim Anlegen verwenden können.",
  noneYet: "Es gibt noch kein Preset.",
  build: "Preset erstellen",
  byDefault: "Standardmäßig angewendet",
  without: "Kein Preset",
  gone: "Gelöschtes Preset",
  /** Where something is created. */
  chooseHelp: "Beim Wechsel bleibt erhalten, was Sie eingegeben haben.",
};
export default presets;
