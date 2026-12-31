import { beforeEach, expect, test, vi } from "vitest";
import { lastModule, placeOfModule, rememberModule } from "./lastModule.ts";

const object = (name: string, block: string) => ({ kind: "object", object: name, block });
const names = (fr: string) => ({ fr, en: fr, es: fr, de: fr, it: fr });
const DATA = {
  structure: {
    blocks: [
      { key: "base", names: names("Module de base") },
      { key: "bare", names: names("Sans objet") },
    ],
    tables: [object("account", "base"), object("m_sales:deal", "sales")],
    links: [],
  },
  modules: [{ key: "sales", labels: { fr: "Ventes" } }],
} as unknown as Parameters<typeof lastModule>[1];

beforeEach(() => {
  const kept = new Map<string, string>();
  vi.stubGlobal("sessionStorage", {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => kept.set(key, value),
  });
});

test("without a module that is known, it is the base one, or that of a type of record", () => {
  expect(lastModule("t", DATA)).toBe("base");
  expect(lastModule("t", DATA, "m_sales:deal")).toBe("sales");
});

test("the last one comes back, for this tenant only", () => {
  rememberModule("t", "sales");
  expect(lastModule("t", DATA)).toBe("sales");
  expect(lastModule("other", DATA)).toBe("base");
  expect(placeOfModule(DATA, "sales").to).toBe("objets/nos-modules/sales");
  expect(placeOfModule(DATA, "base").to).toBe("objets/account");
});

test("one that is gone, or that nothing opens, is left", () => {
  for (const gone of ["deleted", "bare"]) {
    rememberModule("t", gone);
    expect(lastModule("t", DATA)).toBe("base");
  }
});
