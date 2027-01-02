/** What an administrator exposes to the programs that make reports. */
import { number, plural } from "../words.ts";

export default {
  title: "Data for reports",
  subtitle: (tenant: string) => `What a program such as Excel or Power BI can read in ${tenant}.`,
  seenByAll: "Whoever opens a report sees all that the key read, whatever their own rights here.",
  exposed: "Exposed data",
  count: (count: number, all: number) => `${plural(count, "object", "objects")} out of ${all}`,
  none: "Nothing is exposed yet.",
  noneHelp:
    "Tick the objects that your reports need. A program then reads them with an API key, and can never change anything here.",
  base: "Base module",
  module: (name: string) => `${name} module`,
  /** Under the name of an object. */
  people: "Those in charge of the records.",
  with: (tables: string) => `With: ${tables}.`,
  lists: (lists: string) => `Lists: ${lists}.`,
  columns: (count: number, all: number) => `${plural(count, "column", "columns")} out of ${all}`,
  choose: "Columns",
  columnsOf: (object: string) => `Columns of “${object}”`,
  /** Beside a column. */
  personal: "GDPR",
  isNew: "New",
  always: "always",
  several: "several values",
  fresh: "New columns are waiting for your choice",
  freshHelp: "They hold personal data: they do not come out until you tick them.",
  personalOut: (count: number) =>
    count === 1 ? "1 “GDPR” column comes out" : `${count} “GDPR” columns come out`,
  personalComing: (count: number) =>
    count === 1 ? "1 “GDPR” column will come out" : `${count} “GDPR” columns will come out`,
  kept: "Your choice will be kept in the history.",
  losing: "Stop exposing this data?",
  losingHelp:
    "The reports that use it may stop updating. What was already loaded elsewhere stays there.",
  lose: "Stop exposing it",
  cancelling: "Cancel your changes?",
  forget: "Cancel the changes",
  /** In the history. */
  noColumn: "none",
  readers: "Connections that read this data",
  createKey: "Create an API key",
  /** `right`: its name. */
  readersHelp: (right: string) =>
    `An API key reads it if its access profile has the right “${right}”. It lasts a year at most.`,
  noReader: "No API key reads this data yet.",
  address: "Address to give to the program",
  howTo: "How to connect Excel or Power BI",
  steps: [
    "Create an access profile with the right to read the data for reports and the right to see the objects you want, then an API key.",
    "In Excel: Data, Get Data, From Other Sources, From OData Feed. In Power BI: Get data, OData feed.",
    "Paste the address above.",
    "Choose the “Basic” authentication. Type any user name, and the key as the password.",
    "Tick the tables you want: their links are already known.",
  ],
  keyOf: (owner: string) => `API key of ${owner}`,
  readAt: (moment: string) => `Last read: ${moment}`,
  neverRead: "Never used",
  until: (day: string) => `Until ${day}`,
  endsIn: (days: number) =>
    days === 0 ? "Ends today" : `Ends in ${plural(days, "day", "days")}`,
  tooLong: "Refused: it lasts more than a year",
  /** When an access profile gets the right, and where a key is made. */
  longKeys: (count: number, names: string) =>
    count === 1
      ? `This key lasts more than a year: ${names}. It keeps its end and its other rights, but will not be able to read the data for reports.`
      : `These keys last more than a year: ${names}. They keep their end and their other rights, but will not be able to read the data for reports.`,
  aYear: "This access profile reads the data for reports: the key lasts a year at most.",
  onlyYours: (objects: string) =>
    `Your role does not show you every record (${objects}): the reports made with this key will only have those that you see.`,
  /** When someone is anonymised. */
  copies: "Copies may remain elsewhere.",
  copiesHelp: (count: number, names: string) =>
    count === 1
      ? `This connection reads the contacts for reports: ${names}. Ask for its data to be updated there.`
      : `These connections read the contacts for reports: ${names}. Ask for their data to be updated there.`,

  /** The same data, sent each night. */
  snowflake: {
    title: "Sending to Snowflake",
    intro: "Each night, the CRM can send these same data to your company's Snowflake account. Each sending replaces the one before.",
    seenByAll: "All the records go, whatever the rights of each person. Snowflake then decides who reads them, and bills the computing.",
    account: "Snowflake account",
    accountHelp: "For example “myorg-myaccount”, or the address of your account.",
    hour: "Each night at",
    hourHelp: (timezone: string) => `Time in ${timezone}.`,
    names: "Names used in Snowflake",
    username: "User",
    role: "Role",
    warehouse: "Warehouse",
    database: "Database",
    schema: "Schema",
    toDo: "Access still has to be opened in Snowflake",
    toDoHelp: "A Snowflake administrator runs this script once, then you test the connection. Nothing is sent before.",
    script: "Script to run in Snowflake",
    scriptHelp: (role: string) =>
      `The CRM proves who it is with a key: there is no password. Give the role ${role}_READER to whoever should read the data. The last line is for the whole account: it keeps the data that are sent from being read in the query history.`,
    ready: "Sending is set up.",
    waiting: (hour: string) => `The first sending is at ${hour}.`,
    sent: (moment: string, tables: number, rows: number) =>
      `Last sending: ${moment}, ${plural(tables, "table", "tables")}, ${plural(rows, "row", "rows")}.`,
    sending: "Sending…",
    failed: (moment: string) => `The sending of ${moment} did not succeed.`,
    retry: "The data of the last successful sending stay in place. The CRM tries again each hour.",
    tried: "The connection works.",
    stopping: "Stop sending to Snowflake?",
    stoppingHelp: "The CRM forgets its key and sends nothing more. The tables already in Snowflake stay there: delete them there if needed.",
  },

  /** What an administrator prepares: some records of an object, and some columns. */
  prepared: {
    views: "Prepared views",
    viewsHelp: "A view is one more table for your reports: only some records, and some columns. It comes out even if its object is not ticked above.",
    noView: "No view yet.",
    newView: "Prepare a view",
    viewOf: (object: string, columns: number, guard: string | null) =>
      `${object} · ${guard ?? "all the records"} · ${plural(columns, "column", "columns")}`,
    broken: "To fix",
    brokenHelp: "Something that this view needs is no longer there, or its guard depends on who looks. It may not come out any more: fix it.",
    viewIntro: "A prepared view: one more table for your reports, with only these records and these columns.",
    gone: "This view no longer exists",
    name: "1. Name",
    keyHelp: "The technical name never changes afterwards.",
    keyKept: "The technical name does not change any more.",
    key: "Technical name, in English",
    keyExample: "active_customers",
    records: "2. Which records",
    recordsHelp: "An object, and a guard to filter. Archived records do not come out.",
    object: "Object",
    guard: "Only keep (guard, optional)",
    everything: "All the records",
    met: (met: number, total: number) => `${plural(met, "record", "records")} out of ${number(total)}`,
    seeThem: "See them",
    hiddenObject: "This object is not exposed as a whole: only these records and these columns will come out.",
    wholeObject: "This object is also exposed as a whole, with the columns ticked for it.",
    which: "3. Which columns",
    whichHelp: "Those of the object, and those of a linked object when there is a single one.",
    identifier: "Identifier",
    preview: "4. Preview",
    previewHelp: "The first rows, as a report will read them.",
    noRow: "No record to show.",
    chooseFirst: "Tick at least one column.",
    empty: "Empty",
    yes: "Yes",
    no: "No",
    losingColumns: "Remove these columns?",
    losingColumnsHelp: "The reports that use them may stop updating.",
    withdraw: "Remove the columns",
    deleting: (name: string) => `Delete the view “${name}”?`,
    deletingHelp: "The reports that use it will stop updating. No record is deleted.",
    askDeletion: "Delete the view…",
  },
};
