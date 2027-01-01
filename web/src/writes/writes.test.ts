import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { expect, test } from "vitest";
import { callsOf } from "./calls.ts";
import { PEOPLE_ONLY, SCREEN_ONLY, WAITING, WAITING_COUNT } from "./lists.ts";

const SOURCES = resolve(import.meta.dirname, "..");

const found = readdirSync(SOURCES, { recursive: true, encoding: "utf8" })
  .map((name) => name.replaceAll("\\", "/"))
  .filter((name) => /\.tsx?$/.test(name) && !name.endsWith(".test.ts"))
  .filter((name) => !/^(api\/types|writes)\//.test(name))
  .flatMap((name) =>
    callsOf(readFileSync(join(SOURCES, name), "utf8")).map((call) => `${name}: ${call}`),
  );

const listed = [SCREEN_ONLY, PEOPLE_ONLY, WAITING].flatMap((calls) =>
  Object.entries(calls).flatMap(([name, all]) => all.map((call) => `${name}: ${call}`)),
);

/** Those of the first that are not in the second, each one as many times as it is missing. */
function without(all: string[], others: string[]): string[] {
  const left = [...others];
  return all.filter((one) => {
    const at = left.indexOf(one);
    if (at >= 0) left.splice(at, 1);
    return at < 0;
  });
}

test("every way to change something is seen", () => {
  const text = `
    api("POST", "/teams", body);
    api<Team>(
      "PUT",
      \`/teams/\${ids.at(0, 1)}\`,
      body,
    );
    fetch(url, { method: 'DELETE' });
    perform(action, "POST", "/fields");
    perform<Field>(
      action,
      "PUT", "/fields");
    api("GET", "/teams");
    const METHODS = ["GET", "POST", "PUT"];`;
  const calls = ['POST "/teams"', "PUT `/teams/${ids.at(0, 1)}`", "DELETE"];
  expect(callsOf(text)).toEqual(calls);
});

test("a button that changes something is told by the server", () => {
  const help = `These calls change something, but no action of the server tells them.
Tell the action on the server, as crates/modules/schemas/src/menus.rs does, and make the call with
\`perform(action, …)\`: the API then has it too. If it is only for the screen, or only for people, say so
in web/src/writes/lists.ts. Rule: « Boutons et actions » in README.md.`;
  expect(without(found, listed), help).toEqual([]);
});

test("the lists only have what exists", () => {
  const help =
    "These calls are not in the screens any more: take them out of web/src/writes/lists.ts.";
  expect(without(listed, found), help).toEqual([]);
});

test("what waits only gets shorter", () => {
  const help = "Lower WAITING_COUNT when a call follows the rule. Never raise it for a new one.";
  expect(Object.values(WAITING).flat().length, help).toBe(WAITING_COUNT);
});
