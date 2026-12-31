import { expect, test } from "vitest";
import { refusalOf, refusedOn } from "./ways.ts";

const labels = { fr: "Un nom" };
const relation = (key: string, to: string, many: boolean) => ({ key, labels, to, many });
const object = (name: string, ...relations: object[]) => ({
  object: name,
  names: labels,
  one: labels,
  relations,
});
const component = (key: string, reading: string, form: object | null = null) => ({
  key,
  names: labels,
  reading,
  form,
  places: [{ key: "a", names: labels, accepts: [{ type: "information", kind: "text" }] }],
});
const table = (name: string, block: string) => ({ kind: "object", object: name, block });

/** An account has contacts, and a deal of the module « sales » leads to an account. */
const on = (screen: { module: string | null; object: string | null }) =>
  ({
    screen,
    objects: [
      object("account", relation("contacts", "contact", true)),
      object("contact", relation("account", "account", false)),
      object("m_sales:deal", relation("account", "account", false)),
      object("m_claims:claim"),
    ],
    components: [
      component("list", "many"),
      component("card", "one"),
      component("own", "many", { module: "claims" }),
    ],
    modules: [
      { key: "sales", needs: ["base"] },
      { key: "claims", needs: ["base"] },
    ],
    structure: {
      blocks: [{ key: "base" }],
      tables: [
        table("account", "base"),
        table("contact", "base"),
        table("m_sales:deal", "sales"),
        table("m_claims:claim", "claims"),
      ],
    },
  }) as unknown as Parameters<typeof refusedOn>[0];
const PAGE = on({ module: "sales", object: null });
const ACCOUNT = on({ module: null, object: "account" });
const widget = (name: string, form: string) => ({ object: name, component: form, definition: {} });

test("a widget that can go on a screen has no refusal", () => {
  expect(refusalOf(PAGE, widget("m_sales:deal", "list"))).toBeNull();
  expect(refusalOf(ACCOUNT, widget("contact", "list"))).toBeNull();
  expect(refusalOf(ACCOUNT, widget("account", "card"))).toBeNull();
});

test("one that shows a single record does not go where there are several", () => {
  expect(refusalOf(PAGE, widget("m_sales:deal", "card"))).toEqual({ why: "single" });
  expect(refusalOf(ACCOUNT, widget("contact", "card"))).toEqual({ why: "single" });
});

test("what is of a module that is not needed tells which", () => {
  const claims = { module: "claims" };
  expect(refusalOf(PAGE, widget("m_claims:claim", "list"))).toEqual({ why: "object", ...claims });
  expect(refusalOf(PAGE, widget("account", "own"))).toEqual({ why: "form", ...claims });
});

test("what nothing leads to, and what the person may not see", () => {
  expect(refusalOf(ACCOUNT, widget("m_claims:claim", "list"))).toEqual({ why: "apart" });
  expect(refusalOf(ACCOUNT, widget("m_gone:one", "list"))).toEqual({ why: "hidden" });
});

test("only those that cannot go are listed", () => {
  const widgets = [widget("m_sales:deal", "list"), widget("m_sales:deal", "card")];
  const refused = refusedOn({ ...PAGE, widgets } as never);
  expect(refused.map((one) => one.widget)).toEqual([widgets[1]]);
});
