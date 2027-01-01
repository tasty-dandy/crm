import type { Texts } from "../index.ts";

const removal: Texts["removal"] = {
  quoted: (name) => `«${name}»`,
  goesWith: "Che cosa se ne va insieme",
  alone: "Nient'altro se ne va insieme.",
  changes: "Che cosa cambia altrove",
  later:
    "La produzione non cambia ancora. Se contiene schede, sceglierà se archiviarle o eliminarle definitivamente al momento di applicare.",
  archives: "Archiviati",
  notice: "Archiviato. I suoi dati sono conservati in produzione.",
  noticeHere: "Archiviato. I suoi dati sono conservati.",
  lookOnly: "Può guardare che cosa contiene. Nulla si modifica finché è archiviato.",
  archiving: "Archiviazione",
  on: "Il",
  by: "Da",
  kept: "Dati conservati",
  restore: "Ripristinare",
  erase: "Eliminare definitivamente",
  openFirst: "Per ripristinarlo, inizi a modificare le impostazioni di questo ambiente.",
  elsewhere: "Un modulo si ripristina in un ambiente di prova, poi si applica in produzione.",
  withModule: "Il modulo è archiviato: prima lo ripristini.",
  restoring: (name) => `Ripristinare «${name}»?`,
  comeBack: (names) => `Ecco che cosa torna in questo ambiente, senza alcuna scheda: ${names}.`,
  inProduction: (held) => `La produzione ritroverà ${held} quando lo applicherà.`,
  needsToo: (name, needed) =>
    `«${name}» ha bisogno di ${needed}, anch'esso archiviato. Tutto sarà ripristinato insieme.`,
  restoreAll: (count) => (count === 2 ? "Ripristinare entrambi" : "Ripristinare tutto"),
  restored: {
    module: "Il modulo è ripristinato.",
    object: "L'oggetto è ripristinato.",
    table: "La tabella è ripristinata.",
  },
  erasing: (name) => `Eliminare «${name}» definitivamente?`,
  erasingHelp: (held) =>
    `Quando lo applicherà, la produzione perderà ${held}. Un backup è fatto subito prima. La chiave torna libera.`,
  erasingEmpty: "La chiave torna libera.",
  seeModule: "Vedere il modulo archiviato",
  seeObject: "Vedere l'oggetto archiviato",
  rowsOf: (table) => `1 riga di «${table}»`,
  contains: (held) => `La produzione contiene ${held}: che cosa fare?`,
  archiveHelp: "Scompare dalle schermate. I dati restano e possono tornare.",
  eraseHelp: "I dati sono cancellati. Un backup è fatto subito prima.",
  neverErased: "Alcune schede hanno informazioni al suo interno: vengono conservate. Può solo archiviarla.",
  alreadyArchived:
    "È già archiviato. Per conservarlo, lo ripristini nell'ambiente di prova o rinunci a questa modifica.",
  comesBack: (held) =>
    `La produzione ritrova ${held}, con la loro cronologia. I ruoli ritrovano i diritti che avevano. Un backup è fatto subito prima.`,
};
export default removal;
