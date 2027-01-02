/** Values to start with, that the profiles give to people. */
import type { Texts } from "../index.ts";
import { list } from "../../ui/format.ts";
import { number, plural } from "../words.ts";

const presets: Texts["presets"] = {
  title: "Preset",
  one: "Preset",
  intro: "Un preset compila in anticipo dei campi quando si crea qualcosa. Un profilo dice poi chi può usarlo.",
  create: "Nuovo preset",
  name: "Nome del preset",
  example: "Esempio: Francia",
  none: "Nessun preset",
  toEdit: "Per modificare i preset",
  object: "Si applica a",
  objectFixed: "Non cambia più una volta creato il preset.",
  objectHelp: "Sceglierà poi i campi da compilare.",
  fields: "Campi precompilati",
  fieldsHelp: "Aggiunga un campo, poi indichi come compilarlo.",
  noFields: "Ancora nessun campo.",
  addField: "Aggiungi un campo",
  /** How a field is filled. */
  mode: "Compilazione",
  modes: { constant: "Costante", copy: "Copia da una fonte" },
  source: "Fonte",
  value: "Valore",
  profiles: (count) => (count ? plural(count, "profilo", "profili") : "Nessun profilo"),
  deletion: (count) =>
    count === 0
      ? "Nessun profilo lo usa."
      : count === 1
        ? "Un profilo lo usa e non lo proporrà più."
        : `${number(count)} profili lo usano e non lo proporranno più.`,
  imports: (count) => plural(count, "importazione", "importazioni"),
  /** The imports that have it. */
  deletionFor: (imports) =>
    imports.length === 1
      ? `Un'importazione lo usa e attenderà un'altra scelta: ${imports[0]}.`
      : `${number(imports.length)} importazioni lo usano e attenderanno un'altra scelta: ${list(imports)}.`,
  /** In a profile. */
  ofProfile: "Selezioni quelli che queste persone possono scegliere quando creano qualcosa.",
  noneYet: "Non c'è ancora nessun preset.",
  build: "Crea un preset",
  byDefault: "Applicato per impostazione predefinita",
  without: "Nessun preset",
  gone: "Preset eliminato",
  /** Where something is created. */
  chooseHelp: "Cambiandolo si conserva ciò che ha scritto.",
};
export default presets;
