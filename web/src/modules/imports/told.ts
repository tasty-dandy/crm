/** What is said of a file that was sent. */
import type { ImportRun } from "../../api/types/ImportRun.ts";
import { t } from "../../i18n/index.ts";

/** « 32 créées, 208 mises à jour, 5 refusées »: what there is none of is not told. */
export function resultOf(run: ImportRun): string {
  const { counts } = t.imports;
  const parts = [
    run.created > 0 && counts.created(run.created),
    run.updated > 0 && counts.updated(run.updated),
    run.unchanged > 0 && counts.unchanged(run.unchanged),
    run.refused > 0 && counts.refused(run.refused),
  ].filter((part) => part !== false);
  return parts.join(", ") || t.imports.nothingDone;
}

/** « Claire », or « Claire, par ERP » when a program works for her. */
export function senderOf({ by, connection }: Pick<ImportRun, "by" | "connection">): string {
  const name = by ?? t.imports.someone;
  return connection ? t.imports.through(name, connection) : name;
}

/** How many rows are done. */
export const doneOf = (run: ImportRun) =>
  run.state === "undoing"
    ? run.archived + run.restored + run.kept
    : run.created + run.updated + run.unchanged + run.refused;

/** How many there are to do. */
export const toDoOf = (run: ImportRun) =>
  run.state === "undoing" ? run.created + run.updated : run.total;
