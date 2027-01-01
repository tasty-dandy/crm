/** What is exposed to reports, while an administrator changes it. */
import type { DataExposureInput } from "../../api/types/DataExposureInput.ts";
import type { ExposedColumn } from "../../api/types/ExposedColumn.ts";
import type { ExposedObject } from "../../api/types/ExposedObject.ts";
import type { ReportReader } from "../../api/types/ReportReader.ts";

/** In the settings. */
export const FEED_PAGE = "reglages/donnees-rapports";
/** Each view that an administrator prepared. */
export const VIEWS_PAGE = `${FEED_PAGE}/vues`;
/** What a program reads, under the address of the CRM. */
export const FEED_ADDRESS = "/api/v1/data";
/** The right to read it. */
export const READ_FOR_REPORTS = "feed.read";
/** A key that ends sooner is shown as such. */
const SOON = 30;

/** By type of record: those that are exposed, and the columns that come out of each one. */
export interface Draft {
  objects: string[];
  columns: Record<string, string[]>;
}

const keysOf = (object: ExposedObject, which: (column: ExposedColumn) => boolean) =>
  object.columns.flatMap((column) => (column.key !== null && which(column) ? [column.key] : []));

export const draftOf = (objects: ExposedObject[]): Draft => ({
  objects: objects.filter(({ exposed }) => exposed).map(({ object }) => object),
  columns: Object.fromEntries(
    objects.map((one) => [one.object, keysOf(one, ({ included }) => included)]),
  ),
});

const toggled = (all: string[], one: string, on: boolean) =>
  on ? [...all.filter((other) => other !== one), one] : all.filter((other) => other !== one);

export const withObject = (draft: Draft, object: string, on: boolean): Draft => ({
  ...draft,
  objects: toggled(draft.objects, object, on),
});

export const withColumn = (draft: Draft, object: string, key: string, on: boolean): Draft => ({
  ...draft,
  columns: { ...draft.columns, [object]: toggled(draft.columns[object] ?? [], key, on) },
});

/** Every column is said, out or not: one that is in neither came later. */
export const inputOf = (objects: ExposedObject[], draft: Draft): DataExposureInput => ({
  objects: objects
    .filter(({ object }) => draft.objects.includes(object))
    .map((one) => ({
      object: one.object,
      included: keysOf(one, ({ key }) => draft.columns[one.object]!.includes(key!)),
      excluded: keysOf(one, ({ key }) => !draft.columns[one.object]!.includes(key!)),
    })),
});

export const isSame = (objects: ExposedObject[], one: Draft, other: Draft) =>
  JSON.stringify(inputOf(objects, one)) === JSON.stringify(inputOf(objects, other));

/** Whether a column comes out: an identifier always does, with its records. */
export const comesOut = (draft: Draft, object: string, { key }: ExposedColumn) =>
  key === null || draft.columns[object]!.includes(key);

export interface Told {
  object: ExposedObject;
  columns: ExposedColumn[];
}

const told = (
  objects: ExposedObject[],
  which: (object: string, column: ExposedColumn) => boolean,
): Told[] =>
  objects
    .map((object) => ({
      object,
      columns: object.columns.filter((column) => which(object.object, column)),
    }))
    .filter(({ columns }) => columns.length > 0);

const isOut = (draft: Draft, object: string, column: ExposedColumn) =>
  draft.objects.includes(object) && comesOut(draft, object, column);

/** What tells who someone is and comes out: already, or once it is saved. */
export function personalOut(objects: ExposedObject[], before: Draft, draft: Draft) {
  const personal = (out: boolean) =>
    told(
      objects,
      (object, column) =>
        column.personal &&
        isOut(draft, object, column) &&
        isOut(before, object, column) === out,
    );
  return { already: personal(true), coming: personal(false) };
}

/** What does not come out any more once it is saved: reports may rely on it. */
export const lost = (objects: ExposedObject[], before: Draft, draft: Draft) => ({
  objects: objects.filter(
    ({ object }) => before.objects.includes(object) && !draft.objects.includes(object),
  ),
  columns: told(
    objects,
    (object, column) =>
      draft.objects.includes(object) &&
      isOut(before, object, column) &&
      !isOut(draft, object, column),
  ),
});

/** What came since the last choice, and waits for one. */
export const waiting = (objects: ExposedObject[]) =>
  told(
    objects.filter(({ exposed }) => exposed),
    (_, column) => column.is_new && !column.included,
  );

/** The same ones, by module, in the order of the server. Those of the program first. */
export function byModule(objects: ExposedObject[]) {
  const modules: { module: ExposedObject["module"]; objects: ExposedObject[] }[] = [];
  for (const object of objects) {
    const name = JSON.stringify(object.module);
    const known = modules.find(({ module }) => JSON.stringify(module) === name);
    if (known) known.objects.push(object);
    else modules.push({ module: object.module, objects: [object] });
  }
  return modules.toSorted((a, b) => Number(a.module !== null) - Number(b.module !== null));
}

export type Ending = "too_long" | "suspended" | "soon" | "fine";

export const endingOf = (one: Pick<ReportReader, "too_long" | "suspended" | "days_left">): Ending => {
  if (one.too_long) return "too_long";
  if (one.suspended) return "suspended";
  return one.days_left !== null && one.days_left <= SOON ? "soon" : "fine";
};
