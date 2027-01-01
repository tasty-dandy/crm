import { MenuButton } from "../../../ui/Menu.tsx";
import { useDiagramMenu } from "./diagramMenu.ts";

/** At the top of the grid of a table: what the right button offers on it in the diagram. */
export function TableActions({ table }: { table: string }) {
  const { menuOf } = useDiagramMenu([]);
  return <MenuButton {...menuOf({ kind: "table", table })} />;
}
