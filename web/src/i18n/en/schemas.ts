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
    file: "File",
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
  searchable: "Found by the global search",
  searchableHelp: "What people type with Ctrl+K is also looked for in this field.",

  addTo: (name) => `Add: ${name}`,
  addRow: "Add a row",
  addValue: "Add a value",
  emptyList: "Empty list for now",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Deleted type",

  /** Fields that only tell the end of their values. */
  approvals: {
    title: "To approve",
    waitingFor: (field: string) => `Waiting change: ${field}`,
    newValue: (field: string) => `${field}: new value waiting`,
    /** After the name of a person, before the value. */
    proposes: "suggests",
    oldStays: "The old value stays in use until it is approved.",
    together: (fields: string) => `${fields} go together: the answer is for all of them.`,
    alone: "You are the only person in the company: you can approve your own change.",
    /** Before the names of roles, or what follows. */
    approvedBy: "Can be approved by",
    administrator: "an administrator",
    nobody: "Nobody else has this role: an administrator can approve, or add a role.",
    emptied: "clear this field",
    aloneTitle: "Approve your own change?",
    aloneHelp: "Nobody else can do it for now. The history will say that you approved it alone.",
    refuseTitle: "Refuse this change?",
    reason: "Reason",
    refuseHelp: (author: string) => `The old value stays. ${author} sees the reason.`,
    refused: (field: string, by: string | null, at: string | null) =>
      `Change refused: ${field}${by ? `, by ${by}` : ""}${at ? `, ${at}` : ""}.`,
    alreadyAsked: "A new value is already waiting for approval.",
    nothing: "Nothing to approve",
    nothingHelp: "The changes for you to approve will show here.",
    record: "Record",
    change: "Change",
    askedBy: "Requested by",
    /** In the history of a record, after the name of a person. */
    history: {
      created: (field: string) => `requested a change to approve: ${field}`,
      accepted: (field: string) => `accepted the change: ${field}`,
      refused: (field: string) => `refused the change: ${field}`,
      withdrawn: (field: string) => `withdrew their change request: ${field}`,
      cancelled: (field: string) => `cancelled the change request: ${field}`,
      alone: "Approved by its author, the only user of the company.",
    },
  },
  files: {
    none: "None",
    count: (count) => `${count} files`,
    notCopied: "File not copied",
    erased: "Erased",
    erasedNamed: (name) => `${name} (erased)`,
    sent: (size, by, day) => `${size} · ${by}, ${day}`,
    open: (name) => `Open ${name}`,
    download: "Download",
    downloadThis: (name) => `Download ${name}`,
    add: "Add a file",
    addImage: "Drop an image",
    replace: "Replace the file",
    replaceImage: "Replace the image",
    largest: (size) => `${size} at most per file.`,
    order: "The first one is the picture of the record. Drag them to sort them.",
    earlier: (name) => `Move ${name} earlier`,
    later: (name) => `Move ${name} later`,
    sending: (name) => `Sending ${name}`,
    stop: "Stop",
    stopThis: (name) => `Stop sending ${name}`,
    close: (name) => `Dismiss ${name}`,
    wait: "A file is still being sent.",
    removed: "Removed less than 30 days ago",
    putBack: "Put back",
    putBackThis: (name) => `Put back ${name}`,
  },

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

  /** The fields that lead to members or to teams. */
  people: {
    member: "Member of the company",
    team: "Team",
    add: "Add someone",
    addTeam: "Add a team",
    search: "Search for a name",
    noMatch: "No name matches.",
    only: (team) => `Only the people of the team “${team}”.`,
    notSeen: "Being chosen here does not give access to the record.",
    /** In the filter of a list. */
    me: "me",
    myTeam: "my team",
  },
};
export default schemas;
