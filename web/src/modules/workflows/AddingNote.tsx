import { t } from "../../i18n/index.ts";
import type { useAdding } from "./adding.ts";

/** Above the fields of a record that goes in a workflow. */
export function AddingNote({ adding }: { adding: ReturnType<typeof useAdding> }) {
  if (!adding.back) return null;
  const { records } = t.workflows;
  return <p>{adding.isMade ? records.madeNotAdded : records.adding}</p>;
}
