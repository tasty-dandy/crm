/** What relates two records of any objects, and its types. */
import { plural } from "../words.ts";

export default {
  title: "Relaciones",
  type: "Tipo de relación",
  types: "Tipos de relación",
  typesOf: (module: string) => `Tipos de relación del módulo «${module}»`,
  newType: "Nuevo tipo de relación",
  seeAll: "Ver todos los tipos",
  none: "Ningún tipo de relación.",
  intro: "Una relación une dos fichas, del mismo objeto o no: «Aportado por», «Socio de». También se añade en producción.",
  /** In the production, where the other settings cannot be changed. */
  inProduction: "Los objetos, las páginas y las automatizaciones se modifican en una copia. Los tipos de relación se modifican aquí.",
  between: "Entre",
  /** In the table of the types. */
  oneWay: "En un sentido",
  otherWay: "En el otro",
  usage: "Utilizada",
  never: "nunca",
  used: (count: number) => plural(count, "vez", "veces"),
  usedHelp: (times: string) => `Utilizado ${times}: se archiva, y sus objetos ya no cambian.`,
  /** Its relations were all removed. */
  usedBefore: "ya no",
  usedBeforeHelp: "Ya se utilizó: se archiva, y sus objetos ya no cambian.",
  neverUsed: "Nunca utilizado: todavía se puede cambiar todo, o eliminarlo.",
  archivedType: "Archivado: sus relaciones siguen visibles, y nadie añade otras.",
  archived: "Archivado",
  deleteType: "Eliminar el tipo",
  one: "Una sola",
  many: "Varias",
  noCondition: "Ninguna condición",
  /** What « one » or « several » means for these objects. */
  can: (from: string, to: string, several: boolean) =>
    several
      ? `Una ficha «${from}» puede relacionarse con varias fichas «${to}».`
      : `Una ficha «${from}» se relaciona con una sola ficha «${to}».`,
  /** On the page of a record. */
  relation: "Relación",
  record: "Ficha",
  middle: "En medio",
  relate: "Relacionar con una ficha",
  empty: "Ninguna relación.",
  /** One of the two records no longer meets what the type asks. */
  offGuard: "Fuera de condiciones",
  offGuardHelp: "«Fuera de condiciones»: una de las dos fichas ya no cumple la condición de la relación. La relación se mantiene.",
  which: "Qué relación",
  noneOffered: "Ninguna relación es posible para esta ficha.",
  whichRecord: "Qué ficha",
  search: "Buscar por nombre",
  noMatch: "Ninguna ficha coincide.",
  onlyThose: (guard: string) => `Solo se proponen las fichas que cumplen «${guard}».`,
  submit: "Relacionar",
  removing: "¿Quitar la relación?",
  /** Ended by a full stop, then by what its history keeps. */
  noLonger: (relation: string, record: string) => `${relation}: ${record}. Las dos fichas se mantienen`,
  middleArchived: (object: string) => `La ficha «${object}» que la acompaña se archivará.`,

  /** In the history, after the name of who did it. */
  did: {
    added: (name: string | null) => (name ? `ha añadido una relación «${name}»` : "ha añadido una relación"),
    changed: (name: string | null) => (name ? `ha modificado la relación «${name}»` : "ha modificado una relación"),
    removed: (name: string | null) => (name ? `ha quitado la relación «${name}»` : "ha quitado una relación"),
  },
  /** Where a version is put in production. */
  replaces: "Este tipo de relación ya existe en producción: se sustituye, y sus relaciones se mantienen.",
};
