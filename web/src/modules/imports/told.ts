/** What is said of a file that was sent. */
import type { ImportRun } from "../../api/types/ImportRun.ts";
import { t } from "../../i18n/index.ts";

/** « 32 créées, 208 mises à jour »: what there is none of is not told, nor the refused rows. */
export function doneBy(run: ImportRun): string[] {
  const { counts } = t.imports;
  return [
    run.created > 0 && counts.created(run.created),
    run.updated > 0 && counts.updated(run.updated),
    run.unchanged > 0 && counts.unchanged(run.unchanged),
  ].filter((part) => part !== false);
}

/** Those that wait for someone, or that were given up. */
export function refusedBy(run: ImportRun): string | null {
  const { counts } = t.imports;
  const waiting = [
    run.alike > 0 && counts.alike(run.alike),
    run.refused > 0 && counts.refused(run.refused),
  ].filter((part) => part !== false);
  if (waiting.length > 0) return waiting.join(", ");
  return run.abandoned > 0 ? counts.abandoned(run.abandoned) : null;
}

/** « 32 créées, 208 mises à jour, 5 refusées ». */
export const resultOf = (run: ImportRun): string =>
  [...doneBy(run), refusedBy(run)].filter(Boolean).join(", ") || t.imports.nothingDone;

/** « Claire », or « Claire, par ERP » when a program works for her. */
export function senderOf({ by, connection }: Pick<ImportRun, "by" | "connection">): string {
  const name = by ?? t.imports.someone;
  return connection ? t.imports.through(name, connection) : name;
}

/** How many rows are done. */
export function doneOf(run: ImportRun): number {
  if (run.retrying) return run.retried_entered + run.retried_refused + run.retried_alike;
  if (run.state === "undoing") return run.archived + run.restored + run.kept;
  return run.created + run.updated + run.unchanged + run.refused + run.alike + run.abandoned;
}

/** How many there are to do. */
export function toDoOf(run: ImportRun): number {
  if (run.retrying) return run.retried;
  return run.state === "undoing" ? run.created + run.updated : run.total;
}

/** Which of the records of a trial are looked at. */
const PREVIEWED = ["all", "created", "updated", "unchanged"] as const;
export type Previewed = (typeof PREVIEWED)[number];
export const isPreviewed = (shown: string | null): shown is Previewed =>
  PREVIEWED.some((one) => one === shown);
