/** What each country calls the numbers of a company, and how it writes them. */
import type { FormatTexts } from "../words.ts";

const formats: FormatTexts = {
  registrationNumber: {
    FR: "SIREN",
    BE: "Enterprise number",
    CH: "UID",
    LU: "RCS number",
    DE: "Handelsregister",
    ES: "NIF",
    IT: "Codice fiscale",
    GB: "Company number",
  },
  written: {
    registration_number: {
      FR: ["a SIREN", "has 9 digits"],
      BE: ["a Belgian enterprise number", "has 10 digits and starts with 0 or 1"],
      CH: ["a Swiss UID", "is CHE, then 9 digits"],
      LU: ["a Luxembourg RCS number", "has a letter, then digits"],
      DE: ["a Handelsregister number", "is HRA, HRB, GnR, GsR, PR or VR, then digits, with or without its court"],
      ES: ["a Spanish NIF", "has 9 characters: digits, with a letter at the start, at the end or both"],
      IT: ["a codice fiscale", "has 11 digits, or 16 characters for a sole trader"],
      GB: ["a company number", "has 8 characters, including the zeros at the start"],
    },
    vat_number: {
      FR: ["a French VAT number", "is FR, then 2 characters and 9 digits"],
      BE: ["a Belgian VAT number", "is BE, then the 10 digits of the enterprise number"],
      CH: ["a Swiss VAT number", "is the UID, then TVA, MWST or IVA"],
      LU: ["a Luxembourg VAT number", "is LU, then 8 digits"],
      DE: ["a German VAT number", "is DE, then 9 digits"],
      ES: ["a Spanish VAT number", "is ES, then the 9 characters of the NIF"],
      IT: ["an Italian VAT number", "is IT, then 11 digits"],
      GB: ["a UK VAT number", "is GB, or XI in Northern Ireland, then 9 or 12 digits"],
    },
    postal_code: {
      FR: ["a French postcode", "has 5 digits"],
      BE: ["a Belgian postcode", "has 4 digits"],
      CH: ["a Swiss postcode", "has 4 digits and does not start with 0"],
      LU: ["a Luxembourg postcode", "has 4 digits, with or without L- before them"],
      DE: ["a German postcode", "has 5 digits"],
      ES: ["a Spanish postcode", "has 5 digits, and the first two go from 01 to 52"],
      IT: ["an Italian postcode", "has 5 digits"],
      GB: ["a UK postcode", "has letters and digits"],
    },
  },
  checkDigit: "There is a typing error: the check digit does not go with the others.",
  example: (example) => `Example: ${example}.`,
  correct: "Correct it or empty it.",
  notOne: (name) => `This is not ${name}.`,
};
export default formats;
