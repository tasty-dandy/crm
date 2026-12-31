/** What each country calls the numbers of a company, and how it writes them. */
import type { FormatTexts } from "../words.ts";

const formats: FormatTexts = {
  registrationNumber: {
    FR: "SIREN",
    BE: "Numéro d'entreprise",
    CH: "IDE",
    LU: "Numéro RCS",
    DE: "Handelsregister",
    ES: "NIF",
    IT: "Codice fiscale",
    GB: "Company number",
  },
  written: {
    registration_number: {
      FR: ["un SIREN", "a 9 chiffres"],
      BE: ["un numéro d'entreprise belge", "a 10 chiffres et commence par 0 ou 1"],
      CH: ["un IDE suisse", "s'écrit CHE, puis 9 chiffres"],
      LU: ["un numéro RCS luxembourgeois", "a une lettre, puis des chiffres"],
      DE: ["un numéro du Handelsregister", "s'écrit HRA, HRB, GnR, GsR, PR ou VR, puis des chiffres, avec ou sans son tribunal"],
      ES: ["un NIF espagnol", "a 9 caractères : des chiffres, avec une lettre au début, à la fin ou aux deux"],
      IT: ["un codice fiscale", "a 11 chiffres, ou 16 caractères pour une entreprise individuelle"],
      GB: ["un company number", "a 8 caractères, zéros du début compris"],
    },
    vat_number: {
      FR: ["un numéro de TVA français", "s'écrit FR, puis 2 caractères et 9 chiffres"],
      BE: ["un numéro de TVA belge", "s'écrit BE, puis les 10 chiffres du numéro d'entreprise"],
      CH: ["un numéro de TVA suisse", "s'écrit comme l'IDE, puis TVA, MWST ou IVA"],
      LU: ["un numéro de TVA luxembourgeois", "s'écrit LU, puis 8 chiffres"],
      DE: ["un numéro de TVA allemand", "s'écrit DE, puis 9 chiffres"],
      ES: ["un numéro de TVA espagnol", "s'écrit ES, puis les 9 caractères du NIF"],
      IT: ["un numéro de TVA italien", "s'écrit IT, puis 11 chiffres"],
      GB: ["un numéro de TVA britannique", "s'écrit GB, ou XI en Irlande du Nord, puis 9 ou 12 chiffres"],
    },
    postal_code: {
      FR: ["un code postal français", "a 5 chiffres"],
      BE: ["un code postal belge", "a 4 chiffres"],
      CH: ["un code postal suisse", "a 4 chiffres et ne commence pas par 0"],
      LU: ["un code postal luxembourgeois", "a 4 chiffres, avec ou sans L- devant"],
      DE: ["un code postal allemand", "a 5 chiffres"],
      ES: ["un code postal espagnol", "a 5 chiffres, dont les deux premiers vont de 01 à 52"],
      IT: ["un code postal italien", "a 5 chiffres"],
      GB: ["un code postal britannique", "a des lettres et des chiffres"],
    },
  },
  checkDigit: "Une erreur de saisie : le chiffre de contrôle ne correspond pas aux autres.",
  example: (example) => `Exemple : ${example}.`,
  correct: "Corrigez-le ou videz-le.",
  notOne: (name) => `Ce n'est pas ${name}.`,
};
export default formats;
