/** What each country calls the numbers of a company, and how it writes them. */
import type { FormatTexts } from "../words.ts";

const formats: FormatTexts = {
  registrationNumber: {
    FR: "SIREN",
    BE: "Numero d'impresa",
    CH: "IDI",
    LU: "Numero RCS",
    DE: "Handelsregister",
    ES: "NIF",
    IT: "Codice fiscale",
    GB: "Company number",
  },
  written: {
    registration_number: {
      FR: ["un SIREN", "ha 9 cifre"],
      BE: ["un numero d'impresa belga", "ha 10 cifre e inizia con 0 o 1"],
      CH: ["un IDI svizzero", "si scrive CHE, poi 9 cifre"],
      LU: ["un numero RCS lussemburghese", "ha una lettera, poi delle cifre"],
      DE: ["un numero del Handelsregister", "si scrive HRA, HRB, GnR, GsR, PR o VR, poi delle cifre, con o senza il tribunale"],
      ES: ["un NIF spagnolo", "ha 9 caratteri: cifre, con una lettera all'inizio, alla fine o a entrambi"],
      IT: ["un codice fiscale", "ha 11 cifre, o 16 caratteri per un'impresa individuale"],
      GB: ["un company number", "ha 8 caratteri, compresi gli zeri iniziali"],
    },
    vat_number: {
      FR: ["un numero di partita IVA francese", "si scrive FR, poi 2 caratteri e 9 cifre"],
      BE: ["un numero di partita IVA belga", "si scrive BE, poi le 10 cifre del numero d'impresa"],
      CH: ["un numero IVA svizzero", "si scrive come l'IDI, poi TVA, MWST o IVA"],
      LU: ["un numero di partita IVA lussemburghese", "si scrive LU, poi 8 cifre"],
      DE: ["un numero di partita IVA tedesco", "si scrive DE, poi 9 cifre"],
      ES: ["un numero di partita IVA spagnolo", "si scrive ES, poi i 9 caratteri del NIF"],
      IT: ["un numero di partita IVA italiano", "si scrive IT, poi 11 cifre"],
      GB: ["un numero di partita IVA britannico", "si scrive GB, o XI in Irlanda del Nord, poi 9 o 12 cifre"],
    },
    postal_code: {
      FR: ["un CAP francese", "ha 5 cifre"],
      BE: ["un CAP belga", "ha 4 cifre"],
      CH: ["un CAP svizzero", "ha 4 cifre e non inizia con 0"],
      LU: ["un CAP lussemburghese", "ha 4 cifre, con o senza L- davanti"],
      DE: ["un CAP tedesco", "ha 5 cifre"],
      ES: ["un CAP spagnolo", "ha 5 cifre, e le prime due vanno da 01 a 52"],
      IT: ["un CAP italiano", "ha 5 cifre"],
      GB: ["un CAP britannico", "ha lettere e cifre"],
    },
  },
  checkDigit: "C'è un errore di battitura: la cifra di controllo non corrisponde alle altre.",
  example: (example) => `Esempio: ${example}.`,
  correct: "Lo corregga o lo svuoti.",
  notOne: (name) => `Non è ${name}.`,
};
export default formats;
