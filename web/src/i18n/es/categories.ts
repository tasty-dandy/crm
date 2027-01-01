import type { Texts } from "../index.ts";

/** What the external contracts are for, common to the company. */
const texts: Texts["categories"] = {
  title: "Categorías de servicios",
  one: "Categoría",
  intro: "Una categoría dice para qué sirve un contrato externo, como «Servicio de SMS». Todos los módulos de la empresa comparten la misma lista.",
  none: "Ninguna categoría",
  create: "Nueva categoría de servicios",
  submit: "Crear la categoría",
  renaming: (name: string) => `Cambiar el nombre de «${name}»`,
  keyHelp: "Creada a partir del nombre en inglés. Nunca cambia.",
  choose: "Categoría (opcional)",
  without: "Sin categoría",
  missing: "¿No está en la lista?",
  actions: "Acciones",
  noContract: "Ninguno",
  delete: "Eliminar la categoría",
  unused: "Ningún contrato está en ella.",
};

export default texts;
