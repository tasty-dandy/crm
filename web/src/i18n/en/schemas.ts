import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "To edit properties",
  types: {
    text: "Text",
    number: "Number",
    date: "Date",
    boolean: "Yes or no",
    list: "List of values",
    link: "Link to an object",
    object: "Group of fields",
  },
  format: "Format",
  formats: {
    single_line: "Single line",
    multiline: "Several lines",
    mermaid: "Mermaid diagram",
  },
  formatHelp: {
    single_line: "A box on one line.",
    multiline: "A large box, over the whole width.",
    mermaid: "The text of the diagram is typed, and the diagram shows below, over the whole width.",
  },
  diagram: "Diagram",
  diagramOf: (name: string) => `Diagram: ${name}`,
  diagramExample: "Example: flowchart LR, then on a new line A[Quote] --> B[Order]",
  /** `line`: where to look, if it is known. */
  notDrawn: (line: number | null): string =>
    line === null ? "This diagram cannot be drawn." : `This diagram cannot be drawn: check line ${line}.`,
  keptAnyway: "The text will be kept as it is.",

  groupDeletedToo: "The fields of this group will be deleted too.",

  example: "Example: Revenue",
  typeHelp: "The type can change as long as no record has a value for this field.",
  typeInUse: "Some records already have a value for this field: its type cannot change any more.",
  groupExample: "Example: sites, with a city and a floor area. You will choose its fields next.",
  repeatable: "Repeatable in a record",
  several: "Several values possible",
  personal: "Personal data (GDPR)",
  personalHelp:
    "It can tell who someone is. In the record of a contact, the value is emptied when the person is anonymised.",
  personalGroup: "Yes, like the group that has this field.",
  /** In a diagram. */
  personalShort: "GDPR",

  addTo: (name) => `Add: ${name}`,
  addRow: "Add a row",
  addValue: "Add a value",
  emptyList: "Empty list for now",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Deleted type",

  /** Fields that only tell the end of their values. */
  masked: {
    hide: "Hide",
    copy: "Copy",
    copied: "Copied.",
    /** In the history of a record, after the name of a person. */
    shown: (field: string) => `showed the field “${field}”`,
    given: (field: string, service: string) => `gave the field “${field}” to “${service}”`,
    another: (field: string) => `New value for “${field}”`,
    kept: (now: string) => `Currently: ${now}. It stays if you type nothing.`,
    clear: "Clear",
    cleared: "The value will be erased when you save.",
    keep: "Keep the current value",
    unmask: "Everyone will see these values",
    unmaskHelp: "The values of this field will no longer be masked: everyone who sees the record will see them whole, history included.",
    unmaskAnyway: "Stop masking",
  },
};
export default schemas;
