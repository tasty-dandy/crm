import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const own: Texts["own"] = {
  kind: {
    edit: "Eintrag bearbeiten",
    toEdit: "Um diese Einträge anzulegen oder zu bearbeiten",
    archived: "Archivierter Eintrag.",
    nowArchived: "Der Eintrag ist jetzt archiviert.",
    nowRestored: "Der Eintrag ist wiederhergestellt.",
    unknown: "Eintrag nicht gefunden",
    unknownHelp: "Prüfen Sie die Adresse oder suchen Sie den Eintrag in der Liste.",
  },
  list: {
    search: "Namen suchen",
    create: "Neuer Eintrag",
    noneArchived: "Kein archivierter Eintrag",
    seeArchived: "Archivierte Einträge ansehen",
    seeAll: "Zurück zur Liste",
    welcome: "Noch kein Eintrag",
    welcomeHelp: "Legen Sie den ersten an. Ein Name genügt.",
    noMatch: "Kein passender Eintrag",
    noMatchHelp: "Versuchen Sie einen anderen Namen oder weniger Filter.",
    count: (count) => plural(count, "Eintrag", "Einträge"),
  },
  archivedOf: (title) => `${title}: archivierte Einträge`,
  createdAt: "Angelegt am",
  updatedAt: "Geändert am",
  sorts: {
    name: "Name, von A bis Z",
    nameBackwards: "Name, von Z bis A",
    lastCreated: "Zuletzt angelegte zuerst",
    firstCreated: "Zuerst angelegte zuerst",
    lastUpdated: "Zuletzt geänderte zuerst",
  },

  create: "Eintrag anlegen",
  toCreate: "Um einen Eintrag anzulegen",
  askedForEach: (tenant) => `Von ${tenant} für jeden Eintrag verlangt.`,
  restLater: "Der Rest wird später im Eintrag ergänzt.",
};
export default own;
