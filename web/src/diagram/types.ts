import type { ReactNode } from "react";
import type { MenuItem } from "../ui/Menu.tsx";
import type { Point } from "./layout.ts";

/** Colour of the title of a table. */
export type Tone = "main" | "linked" | "list";

export interface TableField {
  key: string;
  label: string;
  /** At the end of the line, e.g. its type. */
  detail: string;
  /** A short word after all that, e.g. "RGPD". */
  mark?: string;
  /** What a magnifier says after its type: it is searched. */
  searched?: string;
  /** Stands out from the others. */
  added?: boolean;
  /** Without it, its name does not change here. */
  renaming?: Renaming;
}

export interface Renaming {
  /** What is changed, which may not be what is shown. */
  name: string;
  /** Of the input, e.g. "Nom au singulier". */
  label: string;
}

/** All the texts are already translated. */
export interface DiagramTable {
  key: string;
  title: string;
  tone: Tone;
  /** Drawn with a dotted border: it is only shown. */
  dotted?: boolean;
  /** Only there for a while: goes below the others, that stay where they are. */
  passing?: boolean;
  /** For those who do not see its colour, e.g. "Liste de valeurs : Types d'adresse". */
  label: string;
  /** Tables of a same column are one above the other, in the order given. */
  column: "left" | "right";
  fields: TableField[];
  /** As for a field. */
  renaming?: Renaming;
  /** Label of its last line, which adds a field. Without it, there is none. */
  adding?: string;
}

export interface DiagramLink {
  key: string;
  /** Read aloud, e.g. "Adresses, Type → Types d'adresse". */
  label: string;
  /** Without a field, from the table itself. */
  from: { table: string; field?: string };
  to: string;
  /** Next to each end, e.g. "n" and "1". */
  ends: [string, string];
  /** What it leads to is not always there. */
  dashed?: boolean;
  /** In the middle of the line, e.g. when it is there. */
  note?: string;
}

export type Selection =
  | { kind: "table"; table: string }
  | { kind: "field"; table: string; field: string }
  | { kind: "link"; link: string };

export type Places = Record<string, Point>;

export interface DiagramTexts {
  /** Of the whole diagram. */
  title: string;
  /** How to go through the fields of a table with the keyboard. */
  tableHelp: string;
  linkHelp: string;
  /** What a link is called. */
  link: string;
  zoomIn: string;
  zoomOut: string;
  /** Of the button that shows this zoom. */
  zoom: (percent: string) => string;
  /** Of the button that shows all the tables. */
  fit: string;
  /** Of the button that goes to what is chosen. */
  focus: string;
  /** Of the button that puts the tables back. */
  tidy: string;
  /** Of the input for the name of a new field. */
  fieldName: string;
  /** Shown on what can be named again. */
  rename: string;
}

/** What opens with the right button, or with the key that does the same. */
export interface DiagramMenu {
  /** What it is about. */
  title: string;
  items: MenuItem[];
  /** E.g. why something cannot be done. */
  note?: ReactNode;
}

/** A table is to be pointed at: until then, nothing else is chosen. */
export interface Picking {
  /** Keys of those that can be. */
  tables: string[];
  onPick: (table: string) => void;
}

export interface DiagramProps {
  tables: DiagramTable[];
  links: DiagramLink[];
  selected: Selection | null;
  onSelect: (selection: Selection) => void;
  picking?: Picking | undefined;
  /** Where tables were moved to, by key. The others have the place that the diagram gives them. */
  places?: Places;
  /** Where some tables were just moved to. Only this diagram knows it until `places` has it. */
  onMove?: (places: Places) => void;
  /** Asks to forget `places`. Without it, only what was moved here is. */
  onTidy?: () => void;
  /** Another value shows all of it again, in the middle. */
  opening?: string;
  /** Once a name is typed. Tells whether it is done: otherwise, it is still there to be corrected. */
  onRename?: (selection: Selection, name: string) => Promise<boolean>;
  onAdd?: (table: string, name: string) => Promise<boolean>;
  /** `null`: on the background. Without it, the menu is the one of the browser. */
  menuOf?: (target: Selection | null) => DiagramMenu;
  /** In a corner. */
  legend?: ReactNode;
  texts: DiagramTexts;
  /** For numbers, e.g. "fr". */
  locale: string;
}
