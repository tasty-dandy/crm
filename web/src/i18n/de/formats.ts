/** What each country calls the numbers of a company, and how it writes them. */
import type { FormatTexts } from "../words.ts";

const formats: FormatTexts = {
  registrationNumber: {
    FR: "SIREN",
    BE: "Unternehmensnummer",
    CH: "UID",
    LU: "RCS-Nummer",
    DE: "Handelsregisternummer",
    ES: "NIF",
    IT: "Codice fiscale",
    GB: "Company number",
  },
  written: {
    registration_number: {
      FR: ["eine SIREN", "hat 9 Ziffern"],
      BE: ["eine belgische Unternehmensnummer", "hat 10 Ziffern und beginnt mit 0 oder 1"],
      CH: ["eine Schweizer UID", "besteht aus CHE und 9 Ziffern"],
      LU: ["eine luxemburgische RCS-Nummer", "hat einen Buchstaben und danach Ziffern"],
      DE: ["eine Handelsregisternummer", "besteht aus HRA, HRB, GnR, GsR, PR oder VR und Ziffern, mit oder ohne Gericht"],
      ES: ["eine spanische NIF", "hat 9 Zeichen: Ziffern, mit einem Buchstaben am Anfang, am Ende oder an beiden Stellen"],
      IT: ["ein Codice fiscale", "hat 11 Ziffern, oder 16 Zeichen bei einem Einzelunternehmen"],
      GB: ["eine Company number", "hat 8 Zeichen, einschließlich der Nullen am Anfang"],
    },
    vat_number: {
      FR: ["eine französische USt-IdNr.", "besteht aus FR, 2 Zeichen und 9 Ziffern"],
      BE: ["eine belgische USt-IdNr.", "besteht aus BE und den 10 Ziffern der Unternehmensnummer"],
      CH: ["eine Schweizer MWST-Nummer", "besteht aus der UID und TVA, MWST oder IVA"],
      LU: ["eine luxemburgische USt-IdNr.", "besteht aus LU und 8 Ziffern"],
      DE: ["eine deutsche USt-IdNr.", "besteht aus DE und 9 Ziffern"],
      ES: ["eine spanische USt-IdNr.", "besteht aus ES und den 9 Zeichen der NIF"],
      IT: ["eine italienische USt-IdNr.", "besteht aus IT und 11 Ziffern"],
      GB: ["eine britische USt-IdNr.", "besteht aus GB, oder XI in Nordirland, und 9 oder 12 Ziffern"],
    },
    postal_code: {
      FR: ["eine französische Postleitzahl", "hat 5 Ziffern"],
      BE: ["eine belgische Postleitzahl", "hat 4 Ziffern"],
      CH: ["eine Schweizer Postleitzahl", "hat 4 Ziffern und beginnt nicht mit 0"],
      LU: ["eine luxemburgische Postleitzahl", "hat 4 Ziffern, mit oder ohne L- davor"],
      DE: ["eine deutsche Postleitzahl", "hat 5 Ziffern"],
      ES: ["eine spanische Postleitzahl", "hat 5 Ziffern, die ersten beiden von 01 bis 52"],
      IT: ["eine italienische Postleitzahl", "hat 5 Ziffern"],
      GB: ["eine britische Postleitzahl", "hat Buchstaben und Ziffern"],
    },
  },
  checkDigit: "Ein Tippfehler: Die Prüfziffer passt nicht zu den anderen Ziffern.",
  example: (example) => `Beispiel: ${example}.`,
  correct: "Bitte berichtigen oder leeren Sie das Feld.",
  // « ein » or « eine » becomes « kein » or « keine ».
  notOne: (name) => `Das ist k${name}.`,
};
export default formats;
