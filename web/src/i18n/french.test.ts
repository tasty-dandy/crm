import { createElement } from "react";
import { expect, it, vi } from "vitest";
import texts from "./fr/index.ts";

const { allBound, bound } = await vi.importActual<typeof import("./french.ts")>("./french.ts");

it("no line ends inside « », nor before a sign that a space comes before", () => {
  expect(bound("Fini : « À relancer » ; encore ?")).toBe(
    "Fini\u00a0: «\u00a0À relancer\u00a0»\u00a0; encore\u00a0?",
  );
  // An address and an hour have none.
  expect(bound("https://exemple.fr, 10:30, un deux")).toBe("https://exemple.fr, 10:30, un deux");
});

it("whatever the texts say has its spaces bound, with the names that they quote", () => {
  const { told } = allBound(texts).workflows;
  expect(told.sent("À relancer")).toBe("A déclenché «\u00a0À relancer\u00a0»");
  const element = createElement("b", null, "« a »");
  const given = { one: "a : b", many: ["« a »"], element, count: 2, none: null };
  expect(allBound(given)).toEqual({
    one: "a\u00a0: b",
    many: ["«\u00a0a\u00a0»"],
    element,
    count: 2,
    none: null,
  });
});
