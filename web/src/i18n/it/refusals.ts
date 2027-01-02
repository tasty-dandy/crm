/** The rules of the company that refuse an action, and going on in spite of them. */
import { enumeration } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Regole «Rifiutare un'azione»",
  kind: "Rifiutare un'azione",
  add: "Aggiungi una regola",
  create: "Aggiungi la regola",
  created: (name: string) => `La regola «${name}» è stata aggiunta.`,
  delete: "Elimina la regola",
  deleted: (name: string) => `La regola «${name}» è stata eliminata.`,
  deleting: "L'azione sarà di nuovo consentita. Nessuna scheda cambia.",
  none: "Nessuna regola.",
  /** What a rule does, on its line. */
  when: (action: string, guard: string) => `${action}, rifiutato se «${guard}»`,
  toFix: "Da correggere",
  /** A field or a role that a rule still has. */
  gone: "Eliminato nel frattempo",
  /** The fields that make the rule refuse, and that it also keeps from being changed. */
  stuck: (fields: string[]) =>
    `Se ${enumeration(fields.map((one) => `«${one}»`))} attiva la regola, nessuno potrà più correggerlo: la regola rifiuterà anche quella modifica.`,
  broken: (name: string) => `La regola «${name}» non può più essere verificata: va corretta. Nel frattempo, rifiuta.`,

  /** Going on all the same. */
  override: "Ignora la regola…",
  anyway: { create: "Crea comunque", edit: "Modifica comunque", archive: "Archivia comunque", restore: "Ripristina comunque", other: "Continua comunque" },
  question: (what: string) => `${what}?`,
  rules: (names: string[]) =>
    `${names.length === 1 ? "Regola: " : "Regole: "}${enumeration(names)}`,
  why: "Motivo",
  whyHelp: "Resta nella cronologia della scheda.",
  once: "Vale solo per questa azione.",
  /** In the history, after the name of who did it. */
  overrode: (rule: string) => `ha ignorato la regola «${rule}»`,
};
