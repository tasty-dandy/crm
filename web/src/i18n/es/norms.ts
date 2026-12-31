import type { Texts } from "../index.ts";

const norms: Texts["norms"] = {
  title: "Normas",
  intro: "Una norma dice cómo debe ser un texto, como un número de contrato.",
  norm: "Norma",
  none: "Ninguna",
  ofCrm: "Del CRM",
  ofTenant: (tenant) => `De ${tenant}`,
  oneOf: (tenant) => `Norma de ${tenant}`,

  rule: "Regla",
  pattern: "Regex",
  patternHelp: "El valor completo debe respetarla.",
  sharedHelp: "Cambiar la regla afecta a todos los campos que la usan.",
  example: "Ejemplo correcto",
  exampleIs: (example) => `Ejemplo: ${example}`,
  message: "Mensaje",
  messageHelp: "Se muestra cuando se rechaza el valor.",
  messageTranslations: "Las traducciones son opcionales.",
  messageIn: (language) => `Mensaje (${language})`,

  try: "Probar",
  value: "Un valor",
  accepted: "✓ Aceptado",
  refused: "✕ Rechazado",

  add: "Nueva norma",
  create: "Crear la norma",
  created: (name) => `La norma «${name}» se ha creado y elegido. Guarde ahora el campo.`,
  createdAlone: (name) => `La norma «${name}» se ha creado. Elíjala en un campo «Texto».`,
  delete: "Eliminar la norma",
  deleted: (name) => `La norma «${name}» se ha eliminado.`,
  unused: "Ningún campo la usa.",
  stays: (fields) =>
    fields === 1
      ? "La norma se conserva mientras exista este campo, aunque esté archivado."
      : "La norma se conserva mientras existan estos campos, aunque estén archivados.",
  nameTaken: (name) => `«${name}» ya existe: elija otro nombre.`,
  changeInCopy:
    "Los ajustes de producción están bloqueados. Cambie la norma en un entorno de prueba y aplíquela después en producción.",

  minimum: "Mínimo",
  maximum: "Máximo",
  emptyLimit: "Vacío: sin límite.",
  notBefore: "No antes de",
  notAfter: "No después de",
  noLimit: "Sin límite",
  entryDay: "El día en que se escribe",
  fixedDate: "Una fecha fija",
  firstDay: "Primer día",
  lastDay: "Último día",

  off: (records, count, partial, norm) =>
    `${partial ? "Al menos " : ""}${records} no ${count === 1 ? "respeta" : "respetan"} ${norm ? "esta norma" : "estos límites"}. Nada está bloqueado: solo se comprueba un valor cuando se cambia.`,
  see: (count) => (count === 1 ? "Ver la ficha" : "Ver las fichas"),
  listed: (field) => `Valor no conforme: ${field}`,
  seeAll: "Ver todo",
};
export default norms;
