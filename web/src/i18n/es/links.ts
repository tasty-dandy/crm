/** The fields that lead to a record of another object. */
import type fr from "../fr/links.ts";

const links: typeof fr = {
  /** In the settings. */
  to: "Hacia",
  pick: "Elegir en el diagrama",
  picking: "En el diagrama, haga clic en el objeto al que lleva este campo.",
  missing: "¿Falta un objeto? Su módulo no está marcado en «Necesita».",
  /** The guards of a link. */
  constraint: "Restricción",
  constraintHelp: "La ficha elegida debe cumplir este guard. Si no, no se guarda nada.",
  noConstraint: "Ninguna",
  searchFilter: "Filtro de búsqueda",
  searchFilterHelp: "La búsqueda solo propone las fichas que cumplen este guard. No se rechaza nada.",
  noSearchFilter: "Ninguno",
  chooseModules: "Elegir los módulos necesarios",
  saveAndReturn: "Guardar y volver al campo",
  modulesSaved: "Los módulos necesarios están guardados. Continúe con su campo.",
  /** Of an object seen from that of another module. */
  elsewhere: "Este objeto viene de otro módulo: se modifica en su propia página.",
  elsewhereShort: "Objeto de otro módulo",
  ofAnother: "de otro módulo",

  /** In the records. */
  search: (name) => `Buscar en «${name}»`,
  noMatch: "Ninguna ficha coincide.",
  /** Until its name is known. */
  reading: "…",
  hidden: "Ficha que no puede ver",
  archived: (name) => `${name} (archivado)`,
  archivedNote: "Archivado",

  /** What comes with a module only leads to what comes with one. */
  delivered: "Solo se pueden elegir los datos entregados con el módulo.",
  noneDelivered: "Ningún dato entregado coincide.",
};
export default links;
