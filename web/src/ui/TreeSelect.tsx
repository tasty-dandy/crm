import type { ReactNode } from "react";
import { Labeled } from "./controls.tsx";
import { Tree, type TreeProps } from "./Tree.tsx";

/** A list to choose from whose choices are a tree: it unfolds with a click, or when typing. */
export function TreeSelect<Node>({
  shown,
  error,
  foot,
  ...tree
}: Omit<TreeProps<Node>, "folded"> & {
  /** What is chosen, as the field tells it. */
  shown: string;
  error?: string | null;
  foot?: ReactNode;
}) {
  return (
    <Labeled label={tree.label} error={error}>
      {(attributes) => <Tree {...tree} folded={{ shown, attributes, foot }} />}
    </Labeled>
  );
}
