/** A message to try a transaction with, made from what its contract says. */
import type { WebhookExposed } from "../../api/types/WebhookExposed.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { MESSAGE_FIELDS } from "../../api/types/catalogue.ts";

/** Fields of an example: nobody reads more, and a contract can lead to the same things without end. */
const MOST = 400;

const FORMATS: Record<string, string> = {
  date: "2026-12-30",
  "date-time": "2026-12-30T14:30:00Z",
  time: "14:30:00Z",
  email: "claire.morvan@example.com",
  uri: "https://www.example.com",
  url: "https://www.example.com",
  uuid: "0198f2a4-5b1e-7c3d-9a60-2f4e8d1b7c55",
};

/** In JSON, ready to be changed. */
export function exampleOf(service: Pick<WebhookExposed, "contract" | "method_field">, method: string): string {
  const { contract, method_field } = service;
  const models = new Map(contract.models.map((model) => [model.key, model]));
  let left = MOST;
  const valueOf = (key: string, shape: ContractShape, above: string[]): JsonValue => {
    let value = simple(key, shape, above);
    for (const wrap of [...shape.wraps].reverse()) value = wrap === "list" ? [value] : { [key]: value };
    return value;
  };
  const simple = (key: string, { kinds, format, example, models: keys }: ContractShape, above: string[]) => {
    if (example !== undefined) return example;
    switch (kinds[0]) {
      case "object":
        return objectOf(keys, above);
      case "list":
        return [];
      case "number":
      case "integer":
        return 1;
      case "boolean":
        return true;
      default:
        // Its own name says what to write there.
        return (format && FORMATS[format]) ?? key;
    }
  };
  // One of several is enough, with all that it is made of.
  const objectOf = ([key]: string[], above: string[]): Record<string, JsonValue> => {
    const model = key === undefined ? undefined : models.get(key);
    if (!model || above.includes(model.key)) return {};
    const inside = [...above, model.key];
    const own = model.fields.flatMap(({ key: name, required, shape }): [string, JsonValue][] => {
      const loops = shape.models.length > 0 && shape.models.every((one) => inside.includes(one));
      if (!required && (loops || left <= 0)) return [];
      left--;
      return [[name, valueOf(name, shape, inside)]];
    });
    const parts = model.parts.map((part) => objectOf([part], inside));
    return Object.assign({}, ...parts, Object.fromEntries(own)) as Record<string, JsonValue>;
  };
  const body = contract.methods.find(({ name }) => name === method)?.body;
  const message = body ? valueOf("message", body, []) : {};
  if (typeof message !== "object" || message === null || Array.isArray(message)) {
    return JSON.stringify(message, null, 2);
  }
  // The CRM writes these ones itself.
  const sent = Object.entries(message).filter(([name]) => !MESSAGE_FIELDS.includes(name));
  const says = method_field === null ? {} : { [method_field]: method };
  return JSON.stringify({ ...says, ...Object.fromEntries(sent), ...says }, null, 2);
}
