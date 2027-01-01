import type { Texts } from "../index.ts";

const removal: Texts["removal"] = {
  quoted: (name) => `“${name}”`,
  goesWith: "What goes with it",
  alone: "Nothing else goes with it.",
  changes: "What changes elsewhere",
  later:
    "Production does not change yet. If it has records, you will choose to archive them or delete them for good when you apply this.",
  archives: "Archived",
  notice: "Archived. Its data is kept in production.",
  noticeHere: "Archived. Its data is kept.",
  lookOnly: "You can look at what it contains. Nothing changes while it is archived.",
  archiving: "Archiving",
  on: "On",
  by: "By",
  kept: "Data kept",
  restore: "Restore",
  erase: "Delete for good",
  openFirst: "To restore it, first start changing the settings of this environment.",
  elsewhere: "A module is restored in a test environment, then applied in production.",
  withModule: "The module is archived: restore it first.",
  restoring: (name) => `Restore “${name}”?`,
  comeBack: (names) => `This comes back in this environment, without any record: ${names}.`,
  inProduction: (held) => `Production will get back ${held} when you apply this.`,
  needsToo: (name, needed) =>
    `“${name}” needs ${needed}, archived too. All of it will be restored together.`,
  restoreAll: (count) => (count === 2 ? "Restore both" : "Restore all"),
  restored: {
    module: "The module is restored.",
    object: "The object is restored.",
    table: "The table is restored.",
  },
  erasing: (name) => `Delete “${name}” for good?`,
  erasingHelp: (held) =>
    `When you apply this, production will lose ${held}. A backup is made just before. The key becomes free again.`,
  erasingEmpty: "The key becomes free again.",
  seeModule: "See the archived module",
  seeObject: "See the archived object",
  rowsOf: (table) => `1 row of “${table}”`,
  contains: (held) => `Production has ${held}: what should happen?`,
  archiveHelp: "It disappears from the screens. The data stays and can come back.",
  eraseHelp: "The data is erased. A backup is made just before.",
  neverErased: "Some records have information in it: it is kept. You can only archive it.",
  alreadyArchived:
    "It is already archived. To keep it, restore it in the test environment, or give up this change.",
  comesBack: (held) =>
    `Production gets back ${held}, with their history. The roles get back the rights they had. A backup is made just before.`,
};
export default removal;
