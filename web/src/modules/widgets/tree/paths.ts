/** The ways from the record of a screen to other records, from the relations that are declared. */
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import type { WidgetRelation } from "../../../api/types/WidgetRelation.ts";
import { named } from "../../../i18n/names.ts";

/** Relations of a path at most. The same on the server: `path.rs`. */
export const MAX_RELATIONS = 3;

/** Where a path starts from, and the relations to follow. */
export interface Way {
  /** A type of record. */
  from: string;
  path: string[];
}

export interface Node extends Way {
  /** Type of record that it leads to. */
  object: string;
  label: string;
  /** Whether it can lead to several records. */
  many: boolean;
  /** What leads there was put away: only for the paths that have it already. */
  archived?: boolean;
}

export const keyOf = ({ from, path }: Way) => [from, ...path].join("/");
export const sameWay = (a: Way, b: Way) => keyOf(a) === keyOf(b);

const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{Mn}/gu, "").trim().toLocaleLowerCase();

const objectOf = (objects: WidgetObject[], name: string) =>
  objects.find(({ object }) => object === name);

/** « Responsable · Utilisateur »: a relation with a name of its own also tells what it leads to. */
function labelOf(relation: WidgetRelation, to: WidgetObject): string {
  const own = named(relation.labels);
  const known = [to.one, to.names].map((labels) => plain(named(labels)));
  return known.includes(plain(own)) ? own : `${own} · ${named(to.one)}`;
}

/** `many`: there is no record to start from, so all of them. */
export function rootOf(objects: WidgetObject[], from: string, many: boolean): Node | null {
  const object = objectOf(objects, from);
  if (!object) return null;
  const label = named(many ? object.names : object.one);
  return { from, path: [], object: from, label, many };
}

/** What is related to a node. Only asked when it is opened: relations can go round for ever. */
export function childrenOf(objects: WidgetObject[], node: Node): Node[] {
  if (node.path.length >= MAX_RELATIONS) return [];
  return (objectOf(objects, node.object)?.relations ?? []).flatMap((relation) => {
    const to = objectOf(objects, relation.to);
    // Those that the person may not see are not there.
    if (!to) return [];
    return [
      {
        from: node.from,
        path: [...node.path, relation.key],
        object: relation.to,
        label: labelOf(relation, to),
        many: node.many || relation.many,
        ...(relation.archived && { archived: true }),
      },
    ];
  });
}

/** The nodes from the root to the end of a path. `null` if a relation is gone. */
export function nodesOf(objects: WidgetObject[], { from, path }: Way, many: boolean): Node[] | null {
  const root = rootOf(objects, from, many);
  if (!root) return null;
  const nodes = [root];
  for (const key of path) {
    const next = childrenOf(objects, nodes.at(-1)!).find((node) => node.path.at(-1) === key);
    if (!next) return null;
    nodes.push(next);
  }
  return nodes;
}

/** « Compte › Contacts ». */
export const told = (nodes: Node[]) => nodes.map(({ label }) => label).join(" › ");

/** Everything that can be reached, the shortest ways first. */
export function reached(objects: WidgetObject[], roots: Node[]): Node[] {
  const found = [...roots];
  // Grows on the way.
  for (const node of found) {
    found.push(...childrenOf(objects, node).filter(({ archived }) => !archived));
  }
  return found;
}

/** Where a text has what is searched, whatever the accents and the case. `null` if nowhere. */
export function matchIn(label: string, search: string): [start: number, end: number] | null {
  const letters = [...label];
  const wanted = plain(search);
  if (!wanted) return null;
  const plains = letters.map((letter) => plain(letter) || letter);
  for (let start = 0; start < letters.length; start++) {
    let text = "";
    for (let end = start; end < letters.length && text.length < wanted.length; end++) {
      text += plains[end];
      if (text === wanted) return [start, end + 1];
    }
  }
  return null;
}

/** Those whose name has what is searched, even in branches that nobody opened. */
export const search = (objects: WidgetObject[], roots: Node[], text: string) =>
  reached(objects, roots).filter(({ label }) => matchIn(label, text));
