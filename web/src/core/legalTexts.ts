import type { LegalDocument } from "../api/types/LegalDocument.ts";
import type { LegalPublisher } from "../api/types/LegalPublisher.ts";
import type { LegalVariable } from "../api/types/LegalVariable.ts";

/** Names in the addresses, as for the other pages. */
export const LEGAL_NAMES: Record<LegalDocument, string> = {
  terms: "conditions",
  notice: "mentions",
};

export const documentNamed = (name: string | undefined) =>
  (Object.keys(LEGAL_NAMES) as LegalDocument[]).find((one) => LEGAL_NAMES[one] === name);

export interface Block {
  title: boolean;
  text: string;
}

/** A line that starts with `#` is a title. An empty one starts another paragraph. */
export function blocksOf(text: string): Block[] {
  const blocks: Block[] = [];
  let open: Block | null = null;
  for (const line of text.split("\n")) {
    if (line.startsWith("#")) {
      blocks.push({ title: true, text: line.replace(/^#+\s*/, "") });
      open = null;
    } else if (!line.trim()) {
      open = null;
    } else if (open) {
      open.text += `\n${line}`;
    } else {
      open = { title: false, text: line };
      blocks.push(open);
    }
  }
  return blocks;
}

/** A variable that is still empty, or the text around. */
export type Piece = string | { missing: LegalVariable };

/** With what each variable stands for. A word between braces that is none stays as it is. */
export function piecesOf(text: string, publisher: LegalPublisher): Piece[] {
  const parts = text.split(/(\{[a-z_]+\})/);
  return parts.flatMap((part): Piece[] => {
    const name = /^\{(.+)\}$/.exec(part)?.[1];
    if (!name || !Object.keys(publisher).includes(name)) return part ? [part] : [];
    const variable = name as LegalVariable;
    return [publisher[variable] || { missing: variable }];
  });
}

/** What a text names and that nobody filled in, each one once. */
export function missingIn(text: string, publisher: LegalPublisher): LegalVariable[] {
  const missing = piecesOf(text, publisher).flatMap((piece) =>
    typeof piece === "string" ? [] : [piece.missing],
  );
  return [...new Set(missing)];
}
