import type { ReactNode, Ref } from "react";

/** A date is written "2026-12-29". `null`: nothing entered. */
export type Value = string | number | boolean | null;

export interface Choice {
  value: string;
  label: string;
  /** Title of the part of a drop-down list that it is in. Those of a same part follow each other. */
  group?: string;
  /** Only shown while it is the value: it cannot be chosen. */
  withdrawn?: true;
}

/** What an input of the screen's own needs, to be tied to its label and its error. */
export interface Control {
  /** To give to the input: the label points to it. */
  id: string;
  /** For what is not a single input. */
  "aria-labelledby": string;
  "aria-describedby": string | undefined;
  "aria-invalid": true | undefined;
}

interface Described {
  key: string;
  /** Already translated, like every text given here. */
  label: string;
  /** Key of the group it is shown in. */
  group: string;
  help?: string;
  /** Something to do about it, under its help. */
  action?: { label: string; onClick: () => void };
  /** What is found about the value, told as soon as it changes. */
  status?: { tone: "success" | "error"; text: string } | undefined;
}

interface Entered extends Described {
  readOnly?: boolean;
  required?: boolean;
  /** Turns the value of a read-only property into a link. */
  onOpen?: () => void;
}

export type Property =
  | (Entered & { type: "number" | "date" | "boolean" })
  /** `code`: every sign counts. */
  | (Entered & { type: "text"; multiline?: boolean; code?: boolean })
  /** A drop-down list, or all the choices side by side when there are few. */
  | (Entered & {
      type: "choice" | "segmented";
      choices: Choice[];
      /** What choosing nothing means. */
      none?: string;
    })
  /**
   * A box to tick, on a line of its own. `detail`: what the name stands for. When it is
   * `disabled`, `help` tells why.
   */
  | (Described & { type: "check"; detail?: string; disabled?: boolean })
  /** `needs`: whether something is there yet, when it cannot stay empty. */
  | (Described & {
      type: "custom";
      needs?: { filled: boolean };
      render: (control: Control) => ReactNode;
    });

/** Something to open, such as a value of a list. */
export interface Row {
  key: string;
  label: string;
  /** Short text at the end of the line. */
  detail?: string;
  /** How deep it is in a tree, from 0. */
  level?: number;
  highlighted?: boolean;
}

export interface Group {
  key: string;
  label: string;
  /** What all of it is for. */
  help?: string;
  /** What its values lead to, under them. Told again when it changes. */
  note?: { tone: "state" | "warning"; text: ReactNode } | undefined;
  rows?: {
    items: Row[];
    /** Shown when there are none. */
    empty: string;
    onOpen: (key: string) => void;
    /** Adds one, under them. */
    add?: { label: string; onClick: () => void };
  };
}

/** The few texts that are not about one property. */
export interface Texts {
  yes: string;
  no: string;
  /** The choice of a list where nothing is chosen. */
  choose: string;
  /** What the dot beside a name means. */
  required: string;
}

export interface PropertyGridProps {
  /**
   * Identifies what is shown. When it changes because of the grid itself, the
   * focus goes to the title instead of being lost.
   */
  subject: string;
  title: string;
  /** What the subject is, above its title. */
  kind?: string;
  /** What the subject is now, above what is told about it. */
  about?: string;
  notice?: { tone: "success" | "warning"; text: ReactNode };
  /** In the order they are shown. */
  groups: Group[];
  properties: Property[];
  values: Record<string, Value>;
  onChange?: (key: string, value: Value) => void;
  /** By key of property. */
  errors?: Record<string, string>;
  /** With a submit button in the footer. `by`: the value of the one pressed, if it has one. */
  onSubmit?: (by?: string) => void;
  /** Key of the property where the cursor is as soon as the subject is shown. */
  startsAt?: string;
  /** The form itself, when there is `onSubmit`. */
  form?: Ref<HTMLFormElement>;
  /** At the right of the title. */
  actions?: ReactNode;
  /** The buttons. */
  footer?: ReactNode;
  texts: Texts;
  /** For numbers and dates that are only read, e.g. "fr". */
  locale: string;
}
