import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { PropertyGrid, type Property, type PropertyGridProps, type Value } from "./index.ts";

const GROUPS = [{ key: "general", label: "Général" }];

function show(props: Partial<PropertyGridProps>): string {
  return renderToStaticMarkup(
    createElement(PropertyGrid, {
      subject: "1",
      title: "Effectif",
      groups: GROUPS,
      properties: [],
      values: {},
      texts: { yes: "Oui", no: "Non", choose: "Choisir", required: "Obligatoire" },
      locale: "fr",
      ...props,
    }),
  );
}

function one(property: Partial<Property>, value: Value, error?: string): string {
  const full = { key: "a", label: "Nom", group: "general", type: "text", ...property } as Property;
  return show({ properties: [full], values: { a: value }, errors: error ? { a: error } : undefined });
}

test("a label, a help and an error are tied to their input", () => {
  const html = one({ help: "Aide" }, "Salon", "Déjà pris");
  const [, id] = /<label[^>]* for="([^"]+)"/.exec(html)!;
  expect(html).toContain(`<input id="${id}" aria-describedby="${id}-error ${id}-help"`);
  expect(html).toContain('aria-invalid="true"');
  expect(html).toContain(`<p id="${id}-error" class="pg-error">Déjà pris</p>`);
  expect(html).toContain(`<p id="${id}-help" class="pg-help">Aide</p>`);
});

test("what must be filled in has a dot, pale once it is", () => {
  const dot = '<span class="pg-required" title="Obligatoire" aria-hidden="true"></span>';
  const pale = dot.replace("pg-required", "pg-required pg-filled");
  expect(one({ required: true }, null)).toContain(`Nom${dot}</label>`);
  expect(one({ required: true }, "Salon")).toContain(`Nom${pale}</label>`);
  const list: Partial<Property> = { type: "choice", choices: [{ value: "a", label: "A" }] };
  expect(one({ ...list, required: true }, null)).toContain(dot);
  // It always has a choice from now on.
  for (const html of [
    one({ ...list, required: true }, "a"),
    one({ required: true, readOnly: true }, null),
    one({}, null),
  ])
    expect(html).not.toContain("pg-required");
  const own: Partial<Property> = { type: "custom", needs: { filled: false }, render: () => null };
  expect(one(own, null)).toContain(dot);
});

test("something can be done about a property, under its help", () => {
  const html = one({ help: "Aide", action: { label: "Agir", onClick: () => {} } }, null);
  expect(html).toContain('Aide</p><button type="button" class="pg-link">Agir</button>');
});

test("no style is written in the page", () => {
  const rows = { items: [{ key: "a", label: "A", level: 7 }], empty: "", onOpen: () => {} };
  const html = show({ groups: [{ ...GROUPS[0]!, rows }] });
  expect(html).toContain("pg-level-4");
  expect(html).toContain('aria-level="8"');
  expect(html).not.toContain("style=");
});

test("a read-only value is told in the words of the person", () => {
  const readOnly = true;
  expect(one({ type: "boolean", readOnly }, false)).toContain("<span>Non</span>");
  expect(one({ type: "date", readOnly }, "2026-12-29")).toContain("<span>29 déc. 2026</span>");
  expect(one({ type: "number", readOnly }, 1.5)).toContain("<span>1,5</span>");
  const choices = [{ value: "b", label: "Bleu" }];
  expect(one({ type: "choice", choices, readOnly }, "b")).toContain("<span>Bleu</span>");
  expect(one({ type: "choice", choices, readOnly }, "gone")).toContain("<span>gone</span>");
});

test("a required choice cannot be emptied once made", () => {
  const property = { type: "boolean", required: true } as const;
  expect(one(property, null)).toContain("Choisir");
  expect(one(property, true)).not.toContain("Choisir");
  expect(one({ type: "boolean" }, true)).toContain("Choisir");
});

test("a property is never hidden by a wrong group", () => {
  expect(() => one({ group: "gone" }, null)).toThrow('property "a": no group "gone"');
});
