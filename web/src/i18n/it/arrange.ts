/** Arranging a screen and its widgets. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const arrange: Texts["arrange"] = {
  customize: "Personalizzare la scheda",
  arranging: (screen) => `Sta personalizzando: ${screen}.`,
  forEveryone: "Tutta l'azienda la vedrà così.",
  toArrange: "Per personalizzare le schede",
  unknown: "Questa schermata non esiste",

  seenWith: "Vedere con",
  otherRecord: "Un'altra scheda…",
  findRecord: "Cercare una scheda",
  noRecordMatch: "Nessuna scheda corrisponde.",
  noRecord: "Nessuna scheda da mostrare per ora: i widget restano vuoti.",
  fixed: "La parte alta della scheda è fissa.",

  reset: "Tornare alla scheda iniziale",
  resetTitle: "Tornare alla scheda iniziale?",
  resetHelp:
    "La scheda riprende subito la sua disposizione originale, per tutta l'azienda. Nessun widget viene eliminato: restano nel menu «+».",
  resetDone: "La scheda ha ripreso la sua disposizione originale.",

  leavingLoses: "Le Sue modifiche alla scheda andranno perse.",
  keepArranging: "Continuare a personalizzare",
  leave: "Uscire",
  changedBy: (name) => `${name ?? "Qualcuno"} ha appena cambiato questa scheda`,
  changedHelp:
    "Niente viene sovrascritto. Ricarichi per vedere la sua versione: le Sue modifiche saranno da rifare.",
  seeTheirs: "Vedere la sua versione",
  stay: "Restare qui",
  quoted: (name) => `«${name}»`,
  toFix: "Un'impostazione manca o non è adatta.",

  /** About the page itself, and where it cannot be composed. */
  ofBase: "Pagina del modulo di base",
  startsFrom: "Parte da",
  suppliedBy: "Fornita da",
  byCrm: "Il CRM: si compone, ma non si elimina",
  sameForAll: "Tutta l'azienda vede la stessa disposizione.",
  layout: "Disposizione",
  asItCame: "È la scheda iniziale.",
  noLongerAsItCame: "Non è più la scheda iniziale.",
  changedByLabel: "Modificata da",
  changedAt: "Modificata il",
  arranged: "modificata",
  elsewhere: "Una scheda si compone in un ambiente di prova, poi si applica in produzione.",
  notOpen: "Per comporre una scheda, inizi a modificare le impostazioni di questo ambiente.",
  createFirst: "Crei una prima scheda per vederla con dati reali.",
  /** `names`: « Opportunités ». */
  seenByRoles: (names) => `I ruoli che hanno il diritto di vedere: ${names}.`,

  section: "Sezione",
  unnamed: "Sezione senza nome",
  name: "Nome",
  nameHelp: "Si vede sopra la sezione. Senza nome, non si vede nulla.",
  arrangement: "Disposizione",
  content: "Contenuto",
  arrangements: { left: "Da sinistra", top: "Dall'alto", tabs: "In linguette" },
  width: "Larghezza",
  widths: { full: "Tutta la larghezza", two_thirds: "Due terzi", half: "Metà", third: "Un terzo" },
  size: "Dimensione",
  sizes: { small: "Piccolo", medium: "Medio", large: "Grande" },
  position: "Posto",
  within: "In",
  directly: "Direttamente sulla scheda",
  emptySection: "Sezione vuota: non si vede sulla scheda.",
  emptyTab: "Linguetta vuota: non si vede sulla scheda.",
  nothingToShow: "Vuoto per ora: questo blocco non si vede in questa scheda.",
  nothingHere: "Niente per ora.",
  addSection: "Aggiungere una sezione",
  addWidget: "Aggiungere un widget",
  tab: "Linguetta",
  newTab: "Nuova linguetta",
  firstTab: "Linguetta 1",
  tooDeep: "Ci sarebbero troppi livelli di sezioni.",
  leaveTabs: "Non usare più le linguette?",
  leaveTabsHelp:
    "Il contenuto delle linguette si seguirà, nel loro ordine. Spariscono solo i loro nomi.",
  leaveTabsConfirm: "Mettere di seguito",

  up: "Spostare su",
  down: "Spostare giù",
  before: "Prima",
  after: "Dopo",
  /** Of a widget that leaves the page. */
  staysOffered: "Resta disponibile nel menu «+».",
  moveThis: (name) => `Spostare «${name}»`,
  setThis: (name) => `Impostare «${name}»`,
  moveHelp: "Frecce per spostare, o trascinare.",
  moved: (name, place, count, within) =>
    `«${name}»: posto ${number(place)} di ${number(count)}, in «${within}».`,
  movedOnScreen: (name, place, count) =>
    `«${name}»: posto ${number(place)} di ${number(count)} sulla scheda.`,
  noFurther: "Non può andare oltre.",
  rename: "Rinominare",
  dragHelp: "Trascinare per spostare",
  renameHelp: "Doppio clic per rinominare",
  widthOf: (name) => `Larghezza di «${name}»`,
  addInside: (name) => `Aggiungere in «${name}»`,
  undone: "Ultima modifica annullata.",
  redone: "Modifica ripristinata.",
  nothingToUndo: "Niente da annullare.",
  nothingToRedo: "Niente da ripristinare.",
  removing: (name) => `Eliminare «${name}»?`,
  removingHelp: (names, count) =>
    count > 1
      ? `${names} lasciano questa scheda. Restano nel menu «+».`
      : `${names} lascia questa scheda. Resta nel menu «+».`,
  removeSection: "Eliminare la sezione",
  removeTab: "Eliminare la linguetta",

  addTo: (section) => `In «${section}»`,
  noneSet: "Per ora nessun widget va qui.",
  refused: "Non vanno su questa scheda",
  /** Under each of them: what keeps it away, and what to do. */
  refusals: {
    hidden: "Lei non ha accesso alle sue schede.",
    object: (module, home) =>
      `Mostra schede del modulo «${module}». Per aggiungerlo, selezioni questo modulo in «Ha bisogno di», in «${home}».`,
    form: (module, home) =>
      `La sua forma viene dal modulo «${module}». Per aggiungerlo, selezioni questo modulo in «Ha bisogno di», in «${home}».`,
    apart: (object) => `Nessun percorso abbastanza breve porta da questa scheda a: ${object}.`,
    single:
      "Mostra una sola scheda, e da qui se ne raggiungono diverse. Cambi la sua forma, per esempio in «Lista».",
  },
  next: "Continuare",
  addHere: "Aggiungere alla scheda",
  deleteWidget: "Eliminare il widget",

  data: "Dati",
  relatedObjects: "Oggetti collegati",
  filter: "Filtrare",
  noObject: "Nessun oggetto collegato corrisponde.",
  ways: (count) => plural(count, "percorso", "percorsi"),
  thisRecord: "la scheda",
  single: "uno solo",
  several: "diversi",
  path: "Percorso",
  found: (name, count, record) => `${name}: ${number(count)}, per ${record}`,
  foundInAll: (name, count) => `${name}: ${number(count)}`,
  chooseObject: "Scelga un oggetto.",
  singleOnly:
    "Questa forma mostra una sola scheda: ci sono solo le relazioni verso una sola scheda.",
  changeObject: "Cambiare oggetto?",
  changeObjectHelp: "Ciò che il widget mostra e il suo guard saranno da scegliere di nuovo.",
  changeObjectConfirm: "Cambiare oggetto",

  form: "Forma",
  what: "Cosa mostrare",
  onlyIf: "Solo se",
  all: "Tutti",
  met: (count, total) => `${number(count)} su ${number(total)}.`,
  sort: "Ordine",
  usualOrder: "Ordine abituale",
  orders: {
    text: ["dalla A alla Z", "dalla Z alla A"],
    number: ["dal più piccolo", "dal più grande"],
    date: ["dal meno recente", "dal più recente"],
    boolean: ["prima no", "prima sì"],
    listed: ["nell'ordine dell'elenco", "nell'ordine inverso dell'elenco"],
  },
  limit: "Al massimo",
  onClick: "Al clic",
  openRecord: "Aprire la scheda",
  nothing: "Niente",
  adds: "Pulsante per aggiungere",
  information: "Informazioni",
  count: "Numero di schede",
  sum: (name) => `Somma: ${name}`,
  average: (name) => `Media: ${name}`,
  addInformation: "Aggiungere un'informazione",
  upThis: (name) => `Spostare su ${name}`,
  downThis: (name) => `Spostare giù ${name}`,

  steps: "Passaggi",
  valuesOf: (name) => `I valori di «${name}»`,
  step: (place) => `Passaggio ${number(place)}`,
  doneIf: "Completato se",
  opensTab: "Apre la linguetta",
  noTab: "Nessuna",
  addStep: "Aggiungere un passaggio",
  inOrder: "In ordine",

  whenShown: "Quando mostrarlo",
  ifRecord: "Se la scheda",
  always: "Sempre",
  whenEmpty: "Se è vuoto",
  hideIt: "Nasconderlo",
  showIt: "Mostrarlo",
  supplied: "Fornito dal CRM",
  suppliedNameHelp: "Senza nome, mantiene il suo.",
  fields: "Campi",
  fieldsHelp:
    "«Tutti» mostra anche i campi aggiunti in seguito. Questa scelta vale solo per questa pagina.",
  whichFields: "Mostrare",
  fieldChoices: { all: "Tutti", chosen: "Una selezione" },
  chosenFields: "In questo ordine",
  addField: "Aggiungere un campo",
  /** Of a widget that other pages have too. */
  alsoOn: (pages) =>
    `Serve anche altrove: ${pages}. Cambiare il suo contenuto lo cambia ovunque.`,
  saveFirst: "Salvi per aprire le sue impostazioni in «Moduli».",
  notSet: "Restano impostazioni da fare.",
  titleNeeded: "Scelga cosa fa da titolo a ogni riga.",
  problems: {
    title: "Dia un titolo.",
    event: "Scelga l'evento.",
    place: "Scelga cosa va qui.",
    steps: "Servono almeno 2 passaggi.",
    step: "Scelga il guard di questo passaggio.",
    text: "Scriva questo testo.",
  },

  hiddenObject: "Lei non vede queste schede: questo widget non Le viene mostrato.",
  goneWidget: "Questo widget non esiste più. Lo tolga.",
  pick: "Selezioni una sezione, una linguetta o un widget per impostarlo.",

  /** In the journal. */
  notThere: (names) => `Tolti: ${names}`,
};

export default arrange;
