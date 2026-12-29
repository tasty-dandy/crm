import { expect, test } from "vitest";
import type { Grant } from "../api/types/Grant.ts";
import type { ScreenModule } from "./module.ts";
import { rightsOf, summaryOf, withPermission } from "./roles.ts";

const grants: Grant[] = [
  { name: "schemas.write", needs: null },
  { name: "accounts.read", needs: null },
  { name: "accounts.write", needs: "accounts.read" },
  { name: "accounts.archive", needs: "accounts.read" },
  { name: "cases.read", needs: null },
  { name: "cases.close", needs: "cases.read" },
];
const block = (name: string, label: string): ScreenModule => ({
  menu: () => [{ path: name, label, icon: "gear", color: "teal", permission: `${name}.read` }],
  routes: [],
});
const rights = rightsOf(grants, [block("accounts", "Comptes"), block("cases", "Dossiers")]);
const summary = (...permissions: string[]) =>
  summaryOf({ id: "", name: "", is_admin: false, is_default: false, permissions }, rights);

test("a new block gets its line by itself", () => {
  expect(rights.records.map(({ name }) => name)).toEqual(["Comptes", "Dossiers"]);
  expect(rights.records[1]!.grants).toEqual({ read: "cases.read" });
  expect(rights.others.map(({ name }) => name)).toEqual(["schemas.write", "cases.close"]);
});

test("a role is told in one line", () => {
  expect(summary()).toBe("Ne permet encore rien.");
  expect(summary("accounts.read", "accounts.write", "cases.read")).toBe(
    "Comptes : voir, créer et modifier. Dossiers : voir.",
  );
  expect(summary("accounts.read", "accounts.write", "accounts.archive", "schemas.write")).toBe(
    "Comptes : tout. Personnaliser les propriétés des fiches.",
  );
});

test("permissions go with those they need", () => {
  const archive = withPermission([], { name: "accounts.archive", given: true }, grants);
  expect(archive.toSorted()).toEqual(["accounts.archive", "accounts.read"]);
  const all = [...archive, "cases.read"];
  expect(withPermission(all, { name: "accounts.read", given: false }, grants)).toEqual([
    "cases.read",
  ]);
});
