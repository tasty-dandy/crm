import { createContext, useContext } from "react";
import type { SuppliedBlock } from "../api/types/SuppliedBlock.ts";
import { named } from "../i18n/names.ts";

/** How the tenant set what a module supplies, on the screen that shows it. */
type Block = Pick<SuppliedBlock, "labels" | "fields">;

export const BlockContext = createContext<Block>({});

/** The title that the tenant gave it, or the one that it has by itself. */
export const useBlockTitle = (usual: string) => named(useContext(BlockContext).labels ?? {}) || usual;

/** The properties that the tenant chose to show there, in this order. All of them otherwise. */
export function useBlockFields<Field extends { key: string }>(all: Field[]): Field[] {
  const { fields } = useContext(BlockContext);
  return fields ? fields.flatMap((key) => all.find((field) => field.key === key) ?? []) : all;
}
