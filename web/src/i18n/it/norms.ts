import type { Texts } from "../index.ts";

const norms: Texts["norms"] = {
  title: "Norme",
  intro: "Una norma dice come deve essere un testo, come un numero di contratto.",
  norm: "Norma",
  none: "Nessuna",
  ofCrm: "Del CRM",
  ofTenant: (tenant) => `Di ${tenant}`,
  oneOf: (tenant) => `Norma di ${tenant}`,

  rule: "Regola",
  pattern: "Regex",
  patternHelp: "L'intero valore deve rispettarla.",
  sharedHelp: "Cambiare la regola vale per tutti i campi che la usano.",
  example: "Esempio corretto",
  exampleIs: (example) => `Esempio: ${example}`,
  message: "Messaggio",
  messageHelp: "Mostrato quando il valore è rifiutato.",
  messageTranslations: "Le traduzioni sono facoltative.",
  messageIn: (language) => `Messaggio (${language})`,

  try: "Prova",
  value: "Un valore",
  accepted: "✓ Accettato",
  refused: "✕ Rifiutato",

  add: "Nuova norma",
  create: "Crea la norma",
  created: (name) => `La norma «${name}» è stata creata e scelta. Salvi ora il campo.`,
  createdAlone: (name) => `La norma «${name}» è stata creata. La scelga in un campo «Testo».`,
  delete: "Elimina la norma",
  deleted: (name) => `La norma «${name}» è stata eliminata.`,
  unused: "Nessun campo la usa.",
  stays: (fields) =>
    fields === 1
      ? "La norma resta finché esiste questo campo, anche archiviato."
      : "La norma resta finché esistono questi campi, anche archiviati.",
  nameTaken: (name) => `«${name}» esiste già: scelga un altro nome.`,
  changeInCopy:
    "Le impostazioni della produzione sono bloccate. Modifichi la norma in un ambiente di prova, poi la applichi in produzione.",

  minimum: "Minimo",
  maximum: "Massimo",
  emptyLimit: "Vuoto: nessun limite.",
  notBefore: "Non prima di",
  notAfter: "Non dopo",
  noLimit: "Nessun limite",
  entryDay: "Il giorno dell'inserimento",
  fixedDate: "Una data fissa",
  firstDay: "Primo giorno",
  lastDay: "Ultimo giorno",

  off: (records, count, partial, norm) =>
    `${partial ? "Almeno " : ""}${records} non ${count === 1 ? "rispetta" : "rispettano"} ${norm ? "questa norma" : "questi limiti"}. Nulla è bloccato: si verifica solo un valore che viene modificato.`,
  see: (count) => (count === 1 ? "Vedi la scheda" : "Vedi queste schede"),
  listed: (field) => `Valore non conforme: ${field}`,
  seeAll: "Vedi tutto",
};
export default norms;
