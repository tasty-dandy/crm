/** A field that the CRM fills in with a number: its counter, and the rule that writes it. */
import type fr from "../fr/numbers.ts";
import { plural } from "../words.ts";

export default {
  next: "Próximo número, aquí",
  advance: "Avanzar",
  advanceTitle: "Avanzar el contador",
  example: (name) => `Ejemplo con «${name}»`,
  exampleAlone: "Ejemplo",
  free: "Probar no consume ningún número.",
  nothing: "Nada: la regla no da ningún número.",
  same: "Esta regla no cuenta: dos fichas tendrán el mismo número, y la segunda será rechazada.",
  all: "Todos los contadores",
  none: "Ningún contador",
  detail: (next) => `próximo: ${next}`,
  given: "Se da al guardar. Solo lectura.",
  later: "Se da al guardar",
  mark: (name) => `¿Numerar «${name}»?`,
  marked: (count) => `${plural(count, "ficha ya existe. Recibirá un número", "fichas ya existen. Recibirán un número, en el orden de su creación")}.`,
  go: "Continuar",
} satisfies typeof fr;
