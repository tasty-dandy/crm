import { expect, test } from "vitest";
import type { ModuleArchive } from "../../../api/types/ModuleArchive.ts";
import { addressOf, archiveAt, pathToArchive } from "./archives.ts";

const archive = (part: Partial<ModuleArchive>): ModuleArchive => ({
  kind: "module",
  specialization: false,
  module: "sales",
  object: null,
  host: null,
  key: "sales",
  labels: { fr: "Ventes" },
  archived_at: "2026-12-12T08:00:00Z",
  by: null,
  held: [],
  tables: [],
  needs: [],
  actions: [],
  ...part,
});

test("each archived thing has an address of its own", () => {
  const all = [
    archive({}),
    archive({ kind: "object", key: "deal" }),
    archive({ kind: "table", object: "accounts", key: "deal" }),
  ];
  const paths = all.map(pathToArchive);
  expect(paths).toEqual([
    "objets/archives/sales",
    "objets/archives/sales/objets/deal",
    "objets/archives/sales/tables/accounts/deal",
  ]);
  for (const one of all) {
    expect(archiveAt(all, pathToArchive(one).slice("objets/archives/".length))).toBe(one);
  }
  expect(archiveAt(all, "sales/objets/other")).toBeUndefined();
  expect(all.map(addressOf)).toEqual([
    "/schemas/modules/sales",
    "/schemas/modules/sales/objects/deal",
    "/schemas/modules/sales/linked_tables/accounts/deal",
  ]);
});
