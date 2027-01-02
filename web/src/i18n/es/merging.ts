import { number, plural } from "../words.ts";

export default {
  merge: "Fusionar",
  title: (name: string) => `Fusionar «${name}»`,
  these: (one: string, other: string) => `Fusionar «${one}» y «${other}»`,
  intro: "Las dos fichas pasan a ser una sola. Elija la que conserva y luego los valores que difieren.",
  other: "La otra ficha",

  differences: "Lo que difiere",
  field: "Campo",
  kept: "Ficha conservada",
  thisOne: "Esta",
  keep: (name: string) => `Conservar «${name}»`,
  take: (field: string, value: string) => `${field}: ${value}`,
  noDifference: "Las dos fichas tienen los mismos valores.",
  same: (count: number) =>
    count === 1 ? "1 campo más es idéntico. Verlo" : `${number(count)} campos más son idénticos. Verlos`,

  joins: (kept: string) => `Lo que pasa a «${kept}»`,
  what: "Qué",
  count: "Cantidad",
  outcome: "Después",
  follows: "Sigue a la ficha conservada.",
  total: (count: number) => `${number(count)} en total.`,
  sameOnBoth: (count: number) => `${number(count)} en ambos lados: se conserva una sola vez.`,
  stops: (count: number) => plural(count, "se detiene.", "se detienen."),

  next: "Continuar",
  back: "Volver",
  onlyOne: "Solo se permite una",
  onlyOneHelp: (what: string) => `«${what}» solo acepta una, y cada ficha tiene la suya.`,
  which: "¿Cuál conserva?",
  ofRecord: (name: string) => `En «${name}»`,

  sure: (other: string, kept: string) => `¿Fusionar «${other}» en «${kept}»?`,
  final: "Una fusión no se puede deshacer.",
  finalHelp: (other: string, kept: string) => `«${other}» se archivará y remitirá a «${kept}».`,
  some: (what: string, count: number) => `${what} (${number(count)})`,
  leaving: (what: string[]) => `Cambian de ficha: ${what.join(", ")}.`,
  stopping: (what: string[]) => `Se detienen: ${what.join(", ")}.`,
  failed: "La fusión no ha podido terminar. Nada ha cambiado.",
  changed: "Una de las dos fichas ha cambiado mientras usted elegía. Compruébelo de nuevo.",

  merged: "Fusionada",
  into: "Fusionada en",
  when: (day: string, by: string | null) => `el ${day}${by ? `, por ${by}` : ""}`,
  onlyRead: "Solo lectura. No se restaura. Buscar su antiguo número lleva a la ficha conservada.",
  told: "ha fusionado esta ficha con otra",
  stoppedBy: "Las dos fichas fusionadas seguían este workflow.",
};
