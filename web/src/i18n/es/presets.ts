/** Values to start with, that the profiles give to people. */
import type { Texts } from "../index.ts";
import { list } from "../../ui/format.ts";
import { number, plural } from "../words.ts";

const presets: Texts["presets"] = {
  title: "Presets",
  one: "Preset",
  intro: "Un preset rellena campos de antemano cuando se crea algo. Un perfil dice después quién puede usarlo.",
  create: "Nuevo preset",
  name: "Nombre del preset",
  example: "Ejemplo: Francia",
  none: "Ningún preset",
  toEdit: "Para modificar los presets",
  object: "Se aplica a",
  objectFixed: "Ya no cambia una vez creado el preset.",
  objectHelp: "Después elegirá los campos que rellenar.",
  fields: "Campos rellenados",
  fieldsHelp: "Añada un campo e indique cómo rellenarlo.",
  noFields: "Todavía no hay ningún campo.",
  addField: "Añadir un campo",
  /** How a field is filled. */
  mode: "Modo de relleno",
  modes: { constant: "Constante", copy: "Copia desde una fuente" },
  source: "Fuente",
  value: "Valor",
  profiles: (count) => (count ? plural(count, "perfil", "perfiles") : "Ningún perfil"),
  deletion: (count) =>
    count === 0
      ? "Ningún perfil lo usa."
      : count === 1
        ? "Un perfil lo usa y dejará de ofrecerlo."
        : `${number(count)} perfiles lo usan y dejarán de ofrecerlo.`,
  imports: (count) => plural(count, "importación", "importaciones"),
  /** The imports that have it. */
  deletionFor: (imports) =>
    imports.length === 1
      ? `Una importación lo usa y esperará otra elección: ${imports[0]}.`
      : `${number(imports.length)} importaciones lo usan y esperarán otra elección: ${list(imports)}.`,
  /** In a profile. */
  ofProfile: "Marque los que estas personas pueden elegir cuando crean algo.",
  noneYet: "Todavía no hay ningún preset.",
  build: "Crear un preset",
  byDefault: "Aplicado por defecto",
  without: "Ningún preset",
  gone: "Preset eliminado",
  /** Where something is created. */
  chooseHelp: "Al cambiarlo se conserva lo que ha escrito.",
};
export default presets;
