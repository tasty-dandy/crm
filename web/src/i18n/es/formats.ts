/** What each country calls the numbers of a company, and how it writes them. */
import type { FormatTexts } from "../words.ts";

const formats: FormatTexts = {
  registrationNumber: {
    FR: "SIREN",
    BE: "Número de empresa",
    CH: "IDE",
    LU: "Número RCS",
    DE: "Handelsregister",
    ES: "NIF",
    IT: "Codice fiscale",
    GB: "Company number",
  },
  written: {
    registration_number: {
      FR: ["un SIREN", "tiene 9 cifras"],
      BE: ["un número de empresa belga", "tiene 10 cifras y empieza por 0 o 1"],
      CH: ["un IDE suizo", "se escribe CHE y luego 9 cifras"],
      LU: ["un número RCS luxemburgués", "tiene una letra y luego cifras"],
      DE: ["un número del Handelsregister", "se escribe HRA, HRB, GnR, GsR, PR o VR y luego cifras, con o sin su tribunal"],
      ES: ["un NIF español", "tiene 9 caracteres: cifras, con una letra al principio, al final o en ambos"],
      IT: ["un codice fiscale", "tiene 11 cifras, o 16 caracteres para un empresario individual"],
      GB: ["un company number", "tiene 8 caracteres, incluidos los ceros del principio"],
    },
    vat_number: {
      FR: ["un número de IVA francés", "se escribe FR y luego 2 caracteres y 9 cifras"],
      BE: ["un número de IVA belga", "se escribe BE y luego las 10 cifras del número de empresa"],
      CH: ["un número de IVA suizo", "se escribe como el IDE y luego TVA, MWST o IVA"],
      LU: ["un número de IVA luxemburgués", "se escribe LU y luego 8 cifras"],
      DE: ["un número de IVA alemán", "se escribe DE y luego 9 cifras"],
      ES: ["un NIF-IVA español", "se escribe ES y luego los 9 caracteres del NIF"],
      IT: ["un número de IVA italiano", "se escribe IT y luego 11 cifras"],
      GB: ["un número de IVA británico", "se escribe GB, o XI en Irlanda del Norte, y luego 9 o 12 cifras"],
    },
    postal_code: {
      FR: ["un código postal francés", "tiene 5 cifras"],
      BE: ["un código postal belga", "tiene 4 cifras"],
      CH: ["un código postal suizo", "tiene 4 cifras y no empieza por 0"],
      LU: ["un código postal luxemburgués", "tiene 4 cifras, con o sin L- delante"],
      DE: ["un código postal alemán", "tiene 5 cifras"],
      ES: ["un código postal español", "tiene 5 cifras, y las dos primeras van de 01 a 52"],
      IT: ["un código postal italiano", "tiene 5 cifras"],
      GB: ["un código postal británico", "tiene letras y cifras"],
    },
  },
  checkDigit: "Hay un error al escribir: la cifra de control no corresponde a las demás.",
  example: (example) => `Ejemplo: ${example}.`,
  correct: "Corríjalo o vacíelo.",
  notOne: (name) => `No es ${name}.`,
};
export default formats;
