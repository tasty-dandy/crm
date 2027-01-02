import { expect, test } from "vitest";
import type { Role } from "../../api/types/Role.ts";
import { roleProperties, roleValues, rolesWith } from "./rights.ts";

const role = (id: string, is_admin = false) => ({ id, key: id, label: id, is_admin }) as unknown as Role;

test("a role that is gone stays until it is unticked", () => {
  const lines = roleProperties([role("a"), role("admin", true)], ["gone"], "who");
  expect(lines.map(({ key }) => key)).toEqual(["roles.a", "roles.gone"]);
  expect(roleValues(lines, ["gone"])).toEqual({ "roles.a": false, "roles.gone": true });
});

test("ticking a role changes only this one", () => {
  expect(rolesWith(["a"], "roles.b", true)).toEqual(["a", "b"]);
  expect(rolesWith(["a", "b"], "roles.a", false)).toEqual(["b"]);
  expect(rolesWith(["a"], "labels.fr", "x")).toBeNull();
});
