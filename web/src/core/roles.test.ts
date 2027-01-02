import { expect, test } from "vitest";
import type { Grant } from "../api/types/Grant.ts";
import type { ScreenModule } from "./module.ts";
import { labelsOf, rightsAmong, rightsOf, summaryOf, usefulScopes, withPermission, withScope } from "./roles.ts";

const grants: Grant[] = [
  { name: "schemas.write", needs: null, scoped: false, part: null },
  { name: "accounts.read", needs: null, scoped: true, part: null },
  { name: "accounts.write", needs: "accounts.read", scoped: false, part: null },
  { name: "accounts.archive", needs: "accounts.read", scoped: false, part: null },
  { name: "cases.read", needs: null, scoped: false, part: null },
  { name: "cases.close", needs: "cases.read", scoped: false, part: null },
];
const block = (name: string, label: string): ScreenModule => ({
  menu: () => [{ path: name, label, icon: "gear", color: "teal", permission: `${name}.read` }],
  routes: [],
});
const rights = rightsOf(grants, [block("accounts", "Comptes"), block("cases", "Dossiers")]);
const role = { id: "", name: "", is_admin: false, is_default: false, scopes: {} };
const summary = (...permissions: string[]) => summaryOf({ ...role, permissions }, rights);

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

test("a role can limit which records are seen", () => {
  expect(rights.records.map(({ scoped }) => scoped)).toEqual([true, false]);
  const permissions = ["accounts.read", "cases.read"];
  const scopes = withScope({}, "accounts.read", "team");
  expect(summaryOf({ ...role, permissions, scopes }, rights)).toBe(
    "Comptes : voir (fiches de l'équipe). Dossiers : voir.",
  );
  expect(withScope(scopes, "accounts.read", null)).toEqual({});
  expect(usefulScopes(scopes, permissions)).toEqual(scopes);
  expect(usefulScopes(scopes, ["cases.read"])).toEqual({});
});

test("an access profile only shows what the person may do", () => {
  const mine = rightsAmong(rights, ["accounts.read", "accounts.write"]);
  expect(mine.records.map(({ name }) => name)).toEqual(["Comptes"]);
  expect(mine.others).toEqual([]);
  // The cell of what they may not do is still known, to say why it is empty.
  expect(mine.records[0]!.grants.archive).toBe("accounts.archive");
  expect(labelsOf(["schemas.write", "accounts.archive"], rights)).toEqual([
    "Comptes : archiver",
    "Personnaliser les propriétés des fiches",
  ]);
});

test("what has rights of its own is under its type of record", () => {
  const conditions = "m_sales:base__accounts__terms";
  const part = { fr: "Conditions", en: "Terms", es: "Condiciones", de: "Bedingungen", it: "Condizioni" };
  const all: Grant[] = [
    ...grants,
    { name: `${conditions}.read`, needs: "accounts.read", scoped: false, part },
    { name: `${conditions}.write`, needs: `${conditions}.read`, scoped: false, part: null },
  ];
  const { records, others } = rightsOf(all, [block("accounts", "Comptes"), block("cases", "Dossiers")]);
  expect(records.map(({ name }) => name)).toEqual(["Comptes", "Conditions", "Dossiers"]);
  expect(records[1]!.grants).toEqual({ read: `${conditions}.read`, write: `${conditions}.write` });
  expect(others.map(({ name }) => name)).toEqual(["schemas.write", "cases.close"]);
  const given = { permissions: ["accounts.read", `${conditions}.read`], scopes: {} };
  expect(summaryOf(given, { records, others })).toBe("Comptes : voir. Comptes, Conditions : voir.");
  expect(withPermission([], { name: `${conditions}.read`, given: true }, all)).toContain("accounts.read");
  const both = ["accounts.read", `${conditions}.read`, `${conditions}.write`];
  expect(withPermission([], { name: both[2]!, given: true }, all).toSorted()).toEqual(both);
  expect(withPermission(both, { name: "accounts.read", given: false }, all)).toEqual([]);
});
