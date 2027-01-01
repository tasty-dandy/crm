/** The rules of the company that refuse an action, and going on in spite of them. */
import { enumeration } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Reglas «Rechazar una acción»",
  kind: "Rechazar una acción",
  add: "Añadir una regla",
  create: "Añadir la regla",
  created: (name: string) => `La regla «${name}» se ha añadido.`,
  delete: "Eliminar la regla",
  deleted: (name: string) => `La regla «${name}» se ha eliminado.`,
  deleting: "La acción volverá a estar permitida. Ninguna ficha cambia.",
  none: "Ninguna regla.",
  /** What a rule does, on its line. */
  when: (action: string, guard: string) => `${action}, rechazado si «${guard}»`,
  toFix: "Por corregir",
  /** A field or a role that a rule still has. */
  gone: "Eliminado desde entonces",
  /** The fields that make the rule refuse, and that it also keeps from being changed. */
  stuck: (fields: string[]) =>
    `Si ${enumeration(fields.map((one) => `«${one}»`))} activa la regla, nadie podrá corregirlo: la regla rechazará también ese cambio.`,
  broken: (name: string) => `La regla «${name}» ya no se puede comprobar: hay que corregirla. Mientras tanto, rechaza.`,

  /** Going on all the same. */
  override: "Omitir la regla…",
  anyway: { create: "Crear de todos modos", edit: "Modificar de todos modos", archive: "Archivar de todos modos", restore: "Restaurar de todos modos", other: "Continuar de todos modos" },
  question: (what: string) => `¿${what}?`,
  rules: (names: string[]) =>
    `${names.length === 1 ? "Regla: " : "Reglas: "}${enumeration(names)}`,
  why: "Motivo",
  whyHelp: "Se guarda en el historial de la ficha.",
  once: "Solo vale para esta acción.",
  /** In the history, after the name of who did it. */
  overrode: (rule: string) => `omitió la regla «${rule}»`,
};
