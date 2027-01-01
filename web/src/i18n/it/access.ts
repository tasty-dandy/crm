/** What a person lets applications and agents do for them. */
import type { Texts } from "../index.ts";

const access: Texts["access"] = {
  title: "Accesso API",
  intro: (tenant) =>
    `Che cosa lascia fare a un'applicazione o a un agente al Suo posto in ${tenant}. Un profilo di accesso non supera mai i Suoi permessi.`,
  mine: "I miei profili di accesso",
  create: "Nuovo profilo di accesso",
  empty: "Nessun profilo di accesso",
  emptyHelp: "Un profilo di accesso dice che cosa un'applicazione o un agente può fare al Suo posto. Non supera mai i Suoi permessi. Ne crei uno o più, e li riutilizzi.",
  example: "Esempio: Sola lettura",
  choose: "Vede solo i Suoi permessi. Deselezioni quelli che l'applicazione non deve avere.",
  missing: "«–»: non ha questo permesso, quindi non può darlo.",
  notYours: "non ha questo permesso",
  noRight: "Il Suo ruolo non Le dà ancora nessun permesso da mettere in un profilo di accesso.",
  lost: (count, rights) =>
    count === 1
      ? `Non ha più questo permesso: ${rights}. Non ha effetto, e tornerà valido se Le viene restituito.`
      : `Non ha più questi permessi: ${rights}. Non hanno effetto, e torneranno validi se Le vengono restituiti.`,
  gained: (count, rights) =>
    count === 1
      ? `Da allora ha ricevuto un nuovo permesso: ${rights}. Non è selezionato.`
      : `Da allora ha ricevuto nuovi permessi: ${rights}. Non sono selezionati.`,
  submit: "Crea il profilo di accesso",
  askDeletion: "Elimina il profilo di accesso…",
  delete: "Elimina il profilo di accesso",
  unused: "Nessuna connessione lo usa.",
  toOpen: "Per creare profili di accesso",
};

export default access;
