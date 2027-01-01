/** The names proposed in other languages, for the whole CRM. */
import type { Texts } from "../index.ts";

const translation: Texts["translation"] = {
  title: "Traducción",
  intro: "Cuando alguien crea un módulo, un objeto, un campo o una página, el CRM propone su nombre en inglés y en los demás idiomas de la empresa. Lo traduce DeepL.",
  sent: "Solo estos nombres se envían a DeepL, nunca el contenido de las fichas.",
  off: "Sin clave: estos nombres se escriben a mano.",
  on: "La traducción está activa.",
  since: (when) => `Clave indicada: ${when}`,
  used: (used, limit) => `${used} caracteres usados de ${limit} en este periodo.`,
  full: "La cuota de DeepL está agotada: hasta el próximo periodo, los nombres se escriben a mano.",
  failing: "La traducción no funciona en este momento.",
  key: "Clave de DeepL",
  newKey: "Nueva clave de DeepL",
  keyHelp: "En su cuenta de DeepL, página de claves API. El CRM la prueba, la cifra y no vuelve a mostrarla.",
  save: "Guardar la clave",
  saved: "Clave guardada.",
  remove: "Quitar la clave",
  removeTitle: "¿Quitar la clave de DeepL?",
  removeHelp: "Estos nombres se escribirán a mano, en todas las empresas.",
};
export default translation;
