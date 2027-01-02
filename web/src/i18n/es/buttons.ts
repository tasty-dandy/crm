import type { Texts } from "../index.ts";

const texts: Texts["buttons"] = {
  confirmation: "Confirmación",
  /** With the roles too, at a step of a workflow. */
  rules: "Confirmación y derechos",
  confirm: "Preguntar «¿Está seguro?»",
  confirmHelp: "No ocurre nada hasta que la persona confirma.",
  confirmWithFields: "Este botón ya abre una ventana para sus campos: la pregunta aparece en ella. No hay una segunda ventana.",
  question: "Pregunta (opcional)",
  who: "Quién puede hacer clic",
  whoHelp: "Sin ningún rol marcado, todos los que pueden modificar la ficha. Con roles marcados, solo ellos, aunque no puedan modificarla. Siempre hay que poder ver la ficha. Un administrador siempre puede hacer clic.",
  unknownRole: "Rol desconocido aquí",
  unknownRoleHelp: "No existe en este entorno. Desmárquelo, o cree el rol deseado y márquelo.",

  sure: "¿Está seguro?",
  done: "Hecho.",

  does: "Lo que desencadena",
  event: "Evento",
  noEvent: "Ningún evento aquí. Cree uno en su módulo, o en un módulo que necesite.",
  condition: "Solo si",
  noCondition: "Siempre",
  otherwise: "Si no, mostrar",
  values: "Lo que transmite el evento",
  valuesHelp: "La ficha mostrada y la persona que hace clic se transmiten siempre.",
  noFields: "La ficha mostrada y la persona que hace clic. Este evento no tiene otro campo.",
  modes: {
    empty: "Dejar vacío",
    ask: "Preguntar a la persona",
    constant: "Valor fijo",
    copy: "Copiado de una ficha",
    text: "Texto por componer",
  },
  askedThen: "Una ventana lo pedirá al hacer clic.",
  leftEmpty: "El evento saldrá sin este campo.",
  effect: "Su único efecto",
  sends: (event) => `Desencadena el evento «${event}».`,
  changesNothing: "No modifica nada en la ficha.",
  workflow: (name) => `Workflow «${name}»`,
  automation: (name) => `Automatismo «${name}»`,
  starts: "inicio",
  atStep: (step) => `etapa «${step}»`,
  unheard: "Nada escucha este evento por ahora. El botón funciona igualmente: el clic se ve en el historial de la ficha.",

  asks: "Campos solicitados",
  roles: (count) => (count === 1 ? "1 rol" : `${count} roles`),
};
export default texts;
