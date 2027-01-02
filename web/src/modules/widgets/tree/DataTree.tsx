import { useState } from "react";
import type { WidgetObject } from "../../../api/types/WidgetObject.ts";
import { t } from "../../../i18n/index.ts";
import { Tree } from "../../../ui/Tree.tsx";
import { childrenOf, keyOf, type Node, search, type Way } from "./paths.ts";

interface Props {
  /** What it chooses, for those who do not see it. */
  label: string;
  objects: WidgetObject[];
  /** The record of the screen, or every type of record. */
  roots: Node[];
  value: Way | null;
  onChoose: (node: Node) => void;
  /** Whether something may be chosen. It can be opened anyway. */
  canChoose?: (node: Node) => boolean;
  /** Those that are left out, with all that they lead to. */
  leaveOut?: (node: Node) => boolean;
}

/**
 * Chooses records from what is related to those of a screen, as deep as they go. A branch is only
 * read when it is opened.
 */
export function DataTree({
  label,
  objects,
  roots,
  value,
  onChoose,
  canChoose = () => true,
  leaveOut = () => false,
}: Props) {
  const [text, setText] = useState("");
  return (
    <Tree
      label={label}
      searchLabel={t.arrange.filter}
      search={text}
      onSearch={setText}
      roots={roots}
      keyOf={keyOf}
      labelOf={(node) => node.label}
      detailOf={(node) => detailOf(node, roots)}
      childrenOf={(node) =>
        childrenOf(objects, node).filter((one) => !one.archived && !leaveOut(one))
      }
      aboveOf={above}
      find={(text) => search(objects, roots, text).filter((one) => !leaveOut(one))}
      toldOf={(count) => (count > 0 ? t.arrange.ways(count) : t.arrange.noObject)}
      // With what leads to the choice.
      startsOpen={[...roots.slice(0, 1).map(keyOf), ...(value ? above(value) : [])]}
      chosen={value && keyOf(value)}
      onChoose={onChoose}
      canChoose={canChoose}
    />
  );
}

/** Keys of all that leads to it, from the root. */
const above = ({ from, path }: Way) =>
  path.map((_, length) => keyOf({ from, path: path.slice(0, length) }));

function detailOf({ path, many }: Node, roots: Node[]) {
  const alone = path.length === 0 && roots.length === 1;
  if (alone && !many) return t.arrange.thisRecord;
  return many ? t.arrange.several : t.arrange.single;
}
