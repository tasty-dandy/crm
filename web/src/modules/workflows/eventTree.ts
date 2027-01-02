/** What can arrive at a step, as a tree: where it comes from, then its type of record or its module. */
import { isLike } from "./search.ts";

/** One thing that can arrive. */
export interface ArrivalChoice {
  /** Name of the event. */
  key: string;
  /** With what it is about: « Ticket · Création ». */
  label: string;
  /** Where it comes from. */
  group: string;
  /** Its type of record or its module, and its own name. Nothing if it is about none. */
  of?: string | undefined;
  name?: string | undefined;
  /** What there is to know about it, such as « Déjà là ». */
  detail?: string | undefined;
}

export interface ArrivalNode {
  key: string;
  label: string;
  /** Keys of all that leads to it, from the root. */
  above: string[];
  inside: ArrivalNode[];
  /** What it chooses. `null` if it only holds others. */
  choice: ArrivalChoice | null;
}

/** In the order where they are given. */
export function arrivalTree(choices: ArrivalChoice[]): ArrivalNode[] {
  const roots: ArrivalNode[] = [];
  const folder = (among: ArrivalNode[], label: string, above: string[]) => {
    const key = `${above.at(-1) ?? ""}/${label}`;
    const there = among.find((one) => one.key === key);
    if (there) return there;
    const made: ArrivalNode = { key, label, above, inside: [], choice: null };
    among.push(made);
    return made;
  };
  for (const choice of choices) {
    const root = folder(roots, choice.group, []);
    const holder = choice.of ? folder(root.inside, choice.of, [root.key]) : root;
    holder.inside.push({
      key: choice.key,
      label: choice.name ?? choice.label,
      above: [...holder.above, holder.key],
      inside: [],
      choice,
    });
  }
  return roots;
}

/** Those that have each word that is looked for, in their name or in what leads to them. */
export function arrivalsLike(nodes: ArrivalNode[], search: string, lead = ""): ArrivalNode[] {
  return nodes.flatMap((node) => {
    const text = `${lead} ${node.label}`;
    return node.choice
      ? isLike(text, search) ? [node] : []
      : arrivalsLike(node.inside, search, text);
  });
}

/** Where they come from is always open, and what is about the record itself too. */
export const openAtFirst = (roots: ArrivalNode[]) => [
  ...roots.map(({ key }) => key),
  ...(roots[0]?.inside ?? []).filter(({ choice }) => !choice).map(({ key }) => key),
];
